use super::components::*;
use super::mode::*;
use super::state::*;
use crate::common::game::bricks::components::{Brick, BrickShapeComponent, BrickStuds};
use crate::common::game::bricks::studs;
use crate::common::game::bricks::studs::{StudsAssets, StudsExtension};
use crate::common::game::physics::PhysicsSimulationState;
use crate::common::net::components::NetworkTransform;
use avian3d::prelude::*;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::Ref;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use lightyear::prelude::*;

pub(crate) fn cleanup_orphaned_visuals(
    mut commands: Commands,
    query_visuals: Query<(Entity, &PlayerVisualChild)>,
    query_parents: Query<Entity, With<crate::common::net::components::Player>>,
) {
    for (entity, visual_child) in &query_visuals {
        if query_parents.get(visual_child.parent).is_err() {
            debug!(
                "CLIENT: Despawning orphaned player visual child {:?} as its parent has been despawned",
                entity
            );
            if let Ok(mut entity_cmd) = commands.get_entity(entity) {
                entity_cmd.despawn();
            }
        }
    }
}

pub(crate) fn attach_character_visuals(
    mut commands: Commands,
    character_assets: Option<Res<crate::client::player::loader::AvatarBodyAssets>>,
    query: Query<
        (
            Entity,
            &crate::common::net::components::Player,
            Option<&LocalPlayer>,
        ),
        (
            With<NeedsCharacterVisuals>,
            Without<CharacterVisualsSpawned>,
            Without<Replicate>,
        ),
    >,
    local_client_id: Option<Res<LocalClientId>>,
) {
    let Some(assets) = character_assets else {
        return;
    };

    let local_id = local_client_id.map(|id| id.0);

    for (entity, player_comp, local_player_opt) in &query {
        let is_local = (local_id == Some(player_comp.client_id)) || local_player_opt.is_some();
        info!(
            "ATTACHING CHARACTER VISUALS TO entity={:?}, client_id={}, is_local={}",
            entity, player_comp.client_id, is_local
        );

        let mut root_cmd = commands.spawn((
            Transform::from_translation(Vec3::new(
                0.0,
                crate::client::player::animation::AVATAR_ROOT_OFFSET_Y,
                0.0,
            ))
            .with_scale(Vec3::splat(crate::client::player::animation::AVATAR_STUD_SCALE)),
            GlobalTransform::default(),
            Visibility::Inherited,
            PlayerVisualChild { parent: entity },
            crate::client::player::animation::AvatarAnimState::default(),
        ));

        if is_local {
            root_cmd.insert(UniqueLocalMaterial);
        }

        let root_id = root_cmd.id();
        let mut rig_limbs = [Entity::PLACEHOLDER; 5];
        for part in &assets.parts {
            let Some(index) = crate::client::player::animation::AvatarLimbKind::ALL
                .iter()
                .position(|kind| kind.part_name() == part.name)
            else {
                let part_id = commands
                    .spawn((
                        Name::new(part.name),
                        Mesh3d(part.mesh.clone()),
                        MeshMaterial3d(part.material.clone()),
                        Transform::default(),
                        GlobalTransform::default(),
                        Visibility::Inherited,
                    ))
                    .id();
                commands.entity(root_id).add_child(part_id);
                continue;
            };
            let kind = crate::client::player::animation::AvatarLimbKind::ALL[index];
            let pivot = kind.pivot();
            let pivot_id = commands
                .spawn((
                    Name::new(part.name),
                    Transform::from_translation(pivot),
                    GlobalTransform::default(),
                    Visibility::Inherited,
                    crate::client::player::animation::AvatarLimb {
                        kind,
                        current: Vec2::ZERO,
                        offset: Vec3::ZERO,
                    },
                ))
                .id();
            let part_id = commands
                .spawn((
                    Mesh3d(part.mesh.clone()),
                    MeshMaterial3d(part.material.clone()),
                    Transform::from_translation(-pivot),
                    GlobalTransform::default(),
                    Visibility::Inherited,
                ))
                .id();
            commands.entity(pivot_id).add_child(part_id);
            commands.entity(root_id).add_child(pivot_id);
            rig_limbs[index] = pivot_id;
        }
        commands.entity(root_id).insert(crate::client::player::animation::AvatarRig {
            limbs: rig_limbs,
        });
        commands.entity(entity).add_child(root_id);

        commands
            .entity(entity)
            .remove::<NeedsCharacterVisuals>()
            .insert(CharacterVisualsSpawned);
    }
}

pub(crate) fn sync_local_player(
    mut commands: Commands,
    query: Query<
        (
            Entity,
            &crate::common::net::components::Player,
            &NetworkTransform,
            &crate::common::net::player_life::PlayerLife,
        ),
        (Without<LocalPlayer>, Without<Replicate>),
    >,
    local_client_id: Option<Res<LocalClientId>>,
    startup_cameras: Query<Entity, With<StartupCamera>>,
    graphics_settings: Option<Res<crate::common::core::performance::GraphicsSettings>>,
    gravity: Res<Gravity>,
) {
    let Some(local_id) = local_client_id else {
        return;
    };
    let local_client_id = local_id.0;
    for (entity, player, network, life) in &query {
        trace!(
            "sync_local_player checking entity={:?}, player client_id={}, expected client_id={}",
            entity, player.client_id, local_client_id
        );
        if player.client_id == local_client_id {
            debug!(
                "Local player match verified! Inserting LocalPlayer and spawning camera on entity: {:?}",
                entity
            );
            // A remote body may already exist if Player arrived before the local ID.
            // Initialize the physics and render poses together before publishing input.
            let pose = Transform {
                translation: network.translation,
                rotation: network.rotation,
                scale: network.scale,
            };
            commands.entity(entity).insert((
                LocalPlayer,
                pose,
                GlobalTransform::from(pose),
                Position(pose.translation),
                Rotation(pose.rotation),
                LinearVelocity(network.velocity),
                LocalInterpState {
                    prev: pose,
                    curr: pose,
                    initialized: true,
                    teleport_epoch: network.teleport_epoch,
                },
            ));
            commands.entity(entity).insert((
                RigidBody::Kinematic,
                Collider::cuboid(2.0 * 0.28, 5.0 * 0.28, 1.17 * 0.28),
                CollisionLayers::from_bits(0b0010, 0b0011),
                LockedAxes::ROTATION_LOCKED,
                CustomPositionIntegration,
                Friction::new(player.friction),
                Restitution::new(player.bounciness),
                GravityScale(crate::server::player::gravity_scale_for_avian(
                    player.gravity,
                    gravity.0.y.abs(),
                )),
                CollidingEntities::default(),
                SleepingDisabled,
                crate::common::game::movement::PlayerMovementPlan::default(),
                TransformInterpolation,
            ));
            if !life.is_alive() {
                commands.entity(entity).insert(ColliderDisabled);
            }

            for camera_entity in &startup_cameras {
                commands.entity(camera_entity).despawn();
            }

            let (player_msaa, player_filter) = graphics_settings
                .as_ref()
                .map(|settings| {
                    (
                        settings.effective_msaa(),
                        settings.effective_shadow_filter(),
                    )
                })
                .unwrap_or((Msaa::Sample4, bevy::light::ShadowFilteringMethod::Gaussian));
            let mut cam_cmd = commands.spawn((
                Camera3d::default(),
                Camera::default(),
                Projection::Perspective(PerspectiveProjection {
                    far: 3000.0,
                    fov: 70.0f32.to_radians(),
                    ..default()
                }),
                crate::client::player::PlayerCamera,
                bevy::audio::SpatialListener::default(),
                crate::client::player::CameraSettings {
                    yaw: 0.0,
                    pitch: -0.35,
                    distance: 4.5,
                    current_distance: 4.5,
                    shift_lock: false,
                    shift_lock_offset: 0.0,
                    target_offset: Vec3::new(0.0, 0.55, 0.0),
                    focus: Vec3::ZERO,
                    focus_initialized: false,
                    occluded_distance: 4.5,
                },
                Transform::from_xyz(0.0, 5.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
                player_msaa,
                player_filter,
            ));

            if app_mode() == "client" {
                cam_cmd.insert(bevy_egui::PrimaryEguiContext);
            }
            if crate::common::core::performance::indirect_drawing_disabled_by_env() {
                cam_cmd.insert(bevy::render::view::NoIndirectDrawing);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn local_body_waits_for_the_authoritative_pose_and_replaces_a_stale_position() {
    use crate::common::net::{components::Player, player_life::PlayerLife};

    let mut app = App::new();
    app.insert_resource(LocalClientId(42))
        .insert_resource(Gravity(Vec3::NEG_Y))
        .add_systems(Update, sync_local_player);
    let pad_center = Vec3::new(0.0, 5.0, 0.0);
    let above_pad = pad_center + Vec3::Y * 2.12;
    let entity = app.world_mut().spawn((
        Player { client_id: 42, ..default() },
        PlayerLife::at_spawn(above_pad),
        Transform::from_translation(pad_center),
        Position(pad_center),
    )).id();
    app.update();
    assert!(app.world().get::<LocalPlayer>(entity).is_none());

    app.world_mut().entity_mut(entity).insert(NetworkTransform {
        translation: above_pad,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
        velocity: Vec3::ZERO,
        teleport_epoch: 2,
    });
    app.update();

    let player = app.world().entity(entity);
    assert!(player.contains::<LocalPlayer>());
    assert_eq!(player.get::<Position>().unwrap().0, above_pad);
    assert_eq!(player.get::<Transform>().unwrap().translation, above_pad);
    let interpolation = player.get::<LocalInterpState>().unwrap();
    assert_eq!(interpolation.prev.translation, above_pad);
    assert_eq!(interpolation.curr.translation, above_pad);
    assert_eq!(interpolation.teleport_epoch, 2);
}

pub(crate) fn sync_local_player_properties(
    gravity: Res<Gravity>,
    mut query: Query<
        (
            &crate::common::net::components::Player,
            &mut GravityScale,
            &mut Friction,
            &mut Restitution,
        ),
        (With<LocalPlayer>, Without<Replicate>),
    >,
) {
    let world_gravity_mag = gravity.0.y.abs();
    for (player, mut gravity_scale, mut friction, mut restitution) in &mut query {
        let new_gravity_scale = GravityScale(crate::server::player::gravity_scale_for_avian(
            player.gravity,
            world_gravity_mag,
        ));
        if *gravity_scale != new_gravity_scale {
            *gravity_scale = new_gravity_scale;
        }
        let new_friction = Friction::new(player.friction);
        if *friction != new_friction {
            *friction = new_friction;
        }
        let new_restitution = Restitution::new(player.bounciness);
        if *restitution != new_restitution {
            *restitution = new_restitution;
        }
    }
}

pub(crate) fn update_local_player_transparency(
    camera_query: Query<&crate::client::player::CameraSettings, With<crate::client::player::PlayerCamera>>,
    local_player_query: Query<(&Children, Option<&crate::common::net::player_life::PlayerLife>), With<LocalPlayer>>,
    child_query: Query<Entity, With<UniqueLocalMaterial>>,
    mut visibility_query: Query<&mut Visibility>,
) {
    let Some(camera_settings) = camera_query.iter().next() else {
        return;
    };
    let Some((children, life)) = local_player_query.iter().next() else {
        return;
    };

    let show = camera_settings.distance > 0.6 || life.is_some_and(|life| !life.is_alive());

    for child in children.iter() {
        if let Ok(child_entity) = child_query.get(child) {
            if let Ok(mut visibility) = visibility_query.get_mut(child_entity) {
                let target = if show {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *visibility != target {
                    *visibility = target;
                }
            }
        }
    }
}
