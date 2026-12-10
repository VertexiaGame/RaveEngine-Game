use super::animation::{AvatarAnimState, AvatarLimb, AvatarLimbKind, AvatarRig};
use crate::client::{LocalPlayer, PlayerVisualChild};
use crate::common::net::player_life::PlayerLife;
use avian3d::prelude::*;
use bevy::prelude::*;

const RAGDOLL_GRAVITY_SCALE: f32 = 0.35;
const RAGDOLL_MAX_SPEED: f32 = 8.0;
const RAGDOLL_INHERITED_SPEED: f32 = 0.45;
const RAGDOLL_LAYER: u32 = 0b1000;
const WORLD_LAYERS: u32 = 0b0101;

#[derive(Component)]
pub(crate) struct AvatarRagdoll {
    pieces: Vec<RagdollPiece>,
    shirt: Option<Entity>,
}

struct RagdollPiece {
    body: Entity,
    visual: Entity,
    rest: Transform,
    center: Vec3,
    scale: Vec3,
}

#[derive(Component)]
pub(super) struct RagdollBodyOf(Entity);

pub(super) fn cleanup_orphaned_ragdolls(
    mut commands: Commands,
    roots: Query<&PlayerVisualChild>,
    players: Query<(), With<PlayerLife>>,
    bodies: Query<(Entity, &RagdollBodyOf)>,
) {
    for (body, owner) in &bodies {
        if !roots
            .get(owner.0)
            .is_ok_and(|root| players.get(root.parent).is_ok())
        {
            commands.entity(body).despawn();
        }
    }
}

fn limb_bounds(kind: AvatarLimbKind) -> (Vec3, Vec3) {
    let (center, size) = match kind {
        AvatarLimbKind::Head => (Vec3::new(0.0, 4.54, 0.0), Vec3::new(1.17, 1.28, 1.17)),
        AvatarLimbKind::LeftArm => (Vec3::new(-1.5, 3.0, 0.0), Vec3::new(1.0, 2.0, 1.0)),
        AvatarLimbKind::RightArm => (Vec3::new(1.5, 3.0, 0.0), Vec3::new(1.0, 2.0, 1.0)),
        AvatarLimbKind::LeftLeg => (Vec3::new(-0.5, 1.0, 0.0), Vec3::new(1.0, 2.0, 1.0)),
        AvatarLimbKind::RightLeg => (Vec3::new(0.5, 1.0, 0.0), Vec3::new(1.0, 2.0, 1.0)),
    };
    (center - kind.pivot(), size)
}

pub(super) fn sync_avatar_ragdolls(
    mut commands: Commands,
    players: Query<(
        &PlayerLife,
        &Transform,
        Option<(&LocalPlayer, &LinearVelocity)>,
    )>,
    roots: Query<(
        Entity,
        &PlayerVisualChild,
        &AvatarRig,
        &Children,
        &Transform,
        &AvatarAnimState,
        Option<&AvatarRagdoll>,
    )>,
    names: Query<&Name>,
    looks: Query<&crate::client::avatar::AvatarVisualState>,
    mut visibility: Query<&mut Visibility>,
    mut avatar_limbs: Query<&mut AvatarLimb>,
    mut visuals: Query<
        &mut Transform,
        (
            Without<PlayerLife>,
            Without<PlayerVisualChild>,
            Without<RagdollBodyOf>,
        ),
    >,
    bodies: Query<(Entity, &RagdollBodyOf, &Transform)>,
) {
    for (root, visual_child, rig, children, root_transform, anim, ragdoll) in &roots {
        let Ok((life, transform, local)) = players.get(visual_child.parent) else {
            continue;
        };
        if let Ok(look) = looks.get(visual_child.parent)
            && let Some(tool) = look.tool
            && let Ok(mut tool_visibility) = visibility.get_mut(tool)
        {
            tool_visibility.set_if_neq(if life.is_alive() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
        if life.is_alive() {
            if let Some(ragdoll) = ragdoll {
                for piece in &ragdoll.pieces {
                    if let Ok((body, _, _)) = bodies.get(piece.body) {
                        commands.entity(body).despawn();
                    }
                    if let Ok(mut visual) = visuals.get_mut(piece.visual) {
                        *visual = piece.rest;
                    }
                    if let Ok(mut limb) = avatar_limbs.get_mut(piece.visual) {
                        limb.current = Vec2::ZERO;
                        limb.offset = Vec3::ZERO;
                    }
                }
                if let Some(shirt) = ragdoll.shirt
                    && let Ok(mut visual) = visuals.get_mut(shirt)
                {
                    *visual = Transform::IDENTITY;
                }
                commands
                    .entity(root)
                    .remove::<AvatarRagdoll>()
                    .insert(AvatarAnimState::default());
            }
            continue;
        }

        let root_world = GlobalTransform::from(transform.mul_transform(*root_transform));
        if let Some(ragdoll) = ragdoll {
            for piece in &ragdoll.pieces {
                let Ok((_, _, body)) = bodies.get(piece.body) else {
                    continue;
                };
                let world_visual = Transform {
                    translation: body.translation - body.rotation * (piece.center * piece.scale),
                    rotation: body.rotation,
                    scale: piece.scale,
                };
                let pose = GlobalTransform::from(world_visual).reparented_to(&root_world);
                if let Ok(mut visual) = visuals.get_mut(piece.visual) {
                    *visual = pose;
                }
                if names
                    .get(piece.visual)
                    .is_ok_and(|name| name.as_str() == "Torso")
                    && let Some(shirt) = ragdoll.shirt
                    && let Ok(mut visual) = visuals.get_mut(shirt)
                {
                    *visual = pose;
                }
            }
            continue;
        }

        let torso = children
            .iter()
            .find(|child| names.get(*child).is_ok_and(|name| name.as_str() == "Torso"));
        let shirt = children.iter().find(|child| {
            names
                .get(*child)
                .is_ok_and(|name| name.as_str() == "TShirt")
        });
        let velocity = local.map_or(anim.velocity, |(_, velocity)| velocity.0);
        let velocity = if velocity.is_finite() {
            (velocity * RAGDOLL_INHERITED_SPEED).clamp_length_max(RAGDOLL_MAX_SPEED)
        } else {
            Vec3::ZERO
        };
        let limbs = AvatarLimbKind::ALL
            .into_iter()
            .zip(rig.limbs)
            .map(|(kind, entity)| {
                let (center, size) = limb_bounds(kind);
                (
                    entity,
                    center,
                    size,
                    Transform::from_translation(kind.pivot()),
                )
            });
        let torso = torso.into_iter().map(|entity| {
            (
                entity,
                Vec3::new(0.0, 3.0, 0.0),
                Vec3::new(2.0, 2.0, 1.0),
                Transform::IDENTITY,
            )
        });
        let mut pieces = Vec::with_capacity(6);
        for (visual, center, size, rest) in limbs.chain(torso) {
            let (Ok(pose), Ok(name)) = (visuals.get(visual), names.get(visual)) else {
                continue;
            };
            let pose = root_world.mul_transform(*pose).compute_transform();
            let collider_size = size * pose.scale * 0.9;
            let body = commands
                .spawn((
                    name.clone(),
                    RagdollBodyOf(root),
                    Transform::from_translation(pose.transform_point(center))
                        .with_rotation(pose.rotation),
                    RigidBody::Dynamic,
                    Collider::cuboid(collider_size.x, collider_size.y, collider_size.z),
                    CollisionLayers::from_bits(RAGDOLL_LAYER, WORLD_LAYERS | RAGDOLL_LAYER),
                    GravityScale(RAGDOLL_GRAVITY_SCALE),
                    MaxLinearSpeed(RAGDOLL_MAX_SPEED),
                    LinearVelocity(velocity),
                    AngularVelocity(pose.rotation * Vec3::new(0.35, 0.0, center.x * 2.0)),
                    SweptCcd::default(),
                ))
                .id();
            pieces.push(RagdollPiece {
                body,
                visual,
                rest,
                center,
                scale: pose.scale,
            });
        }
        commands
            .entity(root)
            .insert(AvatarRagdoll { pieces, shirt });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::player::{CameraSettings, PlayerCamera, play_camera::update_camera};
    use bevy::input::mouse::{MouseMotion, MouseWheel};
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[test]
    fn ragdoll_preserves_poses_and_collisions_while_camera_follows_player_root() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            PhysicsPlugins::default(),
        ))
        .init_asset::<Mesh>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<bevy_egui::EguiUserTextures>()
        .add_message::<MouseMotion>()
        .add_message::<MouseWheel>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .insert_resource(Gravity(
            Vec3::NEG_Y * crate::common::game::movement::DEFAULT_PLAYER_GRAVITY,
        ))
        .add_systems(
            PostUpdate,
            (
                cleanup_orphaned_ragdolls,
                sync_avatar_ragdolls.before(bevy::transform::TransformSystems::Propagate),
                update_camera.before(bevy::transform::TransformSystems::Propagate),
            ),
        );

        let world = app.world_mut();
        world.spawn((
            RigidBody::Static,
            Collider::cuboid(40.0, 1.0, 40.0),
            CollisionLayers::from_bits(0b0100, 0xFFFF_FFFD),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ));
        let parent_pose =
            Transform::from_xyz(2.0, 3.0, -1.0).with_rotation(Quat::from_rotation_y(0.7));
        let player = world
            .spawn((
                PlayerLife::default(),
                parent_pose,
                LocalPlayer,
                LinearVelocity(Vec3::NEG_Y * crate::common::game::movement::MAX_FALL_SPEED),
            ))
            .id();
        let camera = world
            .spawn((
                PlayerCamera,
                Transform::IDENTITY,
                CameraSettings {
                    yaw: 0.0,
                    pitch: 0.0,
                    distance: 4.5,
                    current_distance: 4.5,
                    shift_lock: false,
                    shift_lock_offset: 0.0,
                    target_offset: Vec3::Y * 0.55,
                    focus: Vec3::ZERO,
                    focus_initialized: false,
                    occluded_distance: 4.5,
                },
            ))
            .id();
        let root_pose = Transform::from_xyz(0.0, -0.7, 0.0).with_scale(Vec3::splat(0.28));
        let root = world
            .spawn((
                ChildOf(player),
                root_pose,
                PlayerVisualChild { parent: player },
                AvatarAnimState::default(),
            ))
            .id();
        let limbs = AvatarLimbKind::ALL.map(|kind| {
            world
                .spawn((
                    ChildOf(root),
                    Name::new(kind.part_name()),
                    Transform::from_translation(kind.pivot())
                        .with_rotation(Quat::from_rotation_x(0.2)),
                ))
                .id()
        });
        let torso = world
            .spawn((ChildOf(root), Name::new("Torso"), Transform::IDENTITY))
            .id();
        let shirt = world
            .spawn((ChildOf(root), Name::new("TShirt"), Transform::IDENTITY))
            .id();
        world.entity_mut(root).insert(AvatarRig { limbs });
        app.finish();
        app.cleanup();
        app.update();
        let living_focus = parent_pose.translation + Vec3::Y * 0.55;
        assert_eq!(
            app.world().get::<CameraSettings>(camera).unwrap().focus,
            living_focus
        );

        let expected = limbs
            .into_iter()
            .chain([torso])
            .map(|part| {
                let before = *app.world().get::<GlobalTransform>(part).unwrap();
                (part, before)
            })
            .collect::<Vec<_>>();
        app.world_mut()
            .get_mut::<PlayerLife>(player)
            .unwrap()
            .set_health(0.0);
        app.update();
        let ragdoll = app.world().get::<AvatarRagdoll>(root).unwrap();
        assert_eq!(ragdoll.pieces.len(), 6);
        let focus = |app: &App| app.world().get::<CameraSettings>(camera).unwrap().focus;
        assert_eq!(focus(&app), living_focus);
        let body_ids: Vec<_> = ragdoll.pieces.iter().map(|piece| piece.body).collect();
        for ((visual, before), body) in expected.iter().zip(&body_ids) {
            let after = app.world().get::<GlobalTransform>(*visual).unwrap();
            let piece = ragdoll
                .pieces
                .iter()
                .find(|piece| piece.body == *body)
                .unwrap();
            let body_pose = app.world().get::<Transform>(*body).unwrap();
            assert!(after.translation().abs_diff_eq(before.translation(), 1e-5));
            assert!(after.rotation().abs_diff_eq(before.rotation(), 1e-5));
            assert!(
                body_pose
                    .translation
                    .abs_diff_eq(before.transform_point(piece.center), 1e-5)
            );
            assert_eq!(
                app.world().get::<RigidBody>(*body),
                Some(&RigidBody::Dynamic)
            );
            assert!(app.world().get::<Collider>(*body).is_some());
            let layers = app.world().get::<CollisionLayers>(*body).unwrap();
            assert!(layers.interacts_with(*layers));
            assert!(layers.interacts_with(CollisionLayers::from_bits(0b0001, u32::MAX)));
            assert!(!layers.interacts_with(CollisionLayers::from_bits(0b0010, 0b0011)));
            let velocity = app.world().get::<LinearVelocity>(*body).unwrap().0;
            assert!(velocity.y < 0.0 && velocity.y.abs() < 7.0);
        }

        for _ in 0..6 {
            app.update();
            assert_eq!(focus(&app), living_focus);
        }
        assert!(
            app.world()
                .get::<Transform>(camera)
                .unwrap()
                .translation
                .abs_diff_eq(focus(&app) + Vec3::Z * 4.5, 1e-5)
        );
        for body in &body_ids {
            let velocity = app.world().get::<LinearVelocity>(*body).unwrap().0;
            assert!(velocity.length() <= RAGDOLL_MAX_SPEED + 0.01);
            let height = app.world().get::<Transform>(*body).unwrap().translation.y;
            assert!(height > 1.0, "body fell too quickly, y={height}");
        }

        for &body in &body_ids {
            app.world_mut()
                .entity_mut(body)
                .insert(CollidingEntities::default());
        }
        let mut parts_collided = false;
        for _ in 0..180 {
            app.update();
            parts_collided |= body_ids.iter().any(|body| {
                app.world()
                    .get::<CollidingEntities>(*body)
                    .unwrap()
                    .iter()
                    .any(|other| body_ids.contains(other))
            });
        }
        assert!(parts_collided, "ragdoll parts passed through one another");
        for body in &body_ids {
            let pose = app.world().get::<Transform>(*body).unwrap();
            let bounds = app
                .world()
                .get::<Collider>(*body)
                .unwrap()
                .aabb(pose.translation, pose.rotation);
            assert!(
                bounds.min.y >= -0.02 && pose.translation.y < 1.4,
                "body did not settle on or above the floor, y={}",
                pose.translation.y
            );
        }
        let torso_pose = app.world().get::<GlobalTransform>(torso).unwrap();
        assert!(
            torso_pose
                .translation()
                .distance(expected[5].1.translation())
                > 1.0
        );
        assert_eq!(app.world().get::<GlobalTransform>(shirt), Some(torso_pose));

        let moved_root = Vec3::new(1.0, 5.0, 2.0);
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = moved_root;
        app.update();
        let moved_focus = moved_root + Vec3::Y * 0.55;
        assert_eq!(focus(&app), moved_focus);

        app.world_mut()
            .get_mut::<PlayerLife>(player)
            .unwrap()
            .respawn(crate::common::net::player_life::PLAYER_SPAWN_POSITION);
        app.update();
        assert!(app.world().get::<AvatarRagdoll>(root).is_none());
        assert_eq!(focus(&app), moved_focus);
        assert_eq!(
            app.world().get::<Transform>(torso),
            Some(&Transform::IDENTITY)
        );
        assert_eq!(
            app.world().get::<Transform>(shirt),
            Some(&Transform::IDENTITY)
        );
        assert!(
            body_ids
                .iter()
                .all(|body| app.world().get_entity(*body).is_err())
        );

        app.world_mut()
            .get_mut::<PlayerLife>(player)
            .unwrap()
            .set_health(0.0);
        app.update();
        assert!(app.world().get::<AvatarRagdoll>(root).is_some());
        app.world_mut().despawn(player);
        app.update();
        assert_eq!(
            app.world_mut()
                .query::<&RagdollBodyOf>()
                .iter(app.world())
                .count(),
            0
        );
    }
}
