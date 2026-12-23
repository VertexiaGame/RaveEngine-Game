use crate::common::game::assets::MeshAssetCache;
use crate::common::game::assets::components::Mesh as MeshComponent;
use crate::scripting::ecs::DetachedInstance;
use avian3d::prelude::*;
use bevy::ecs::world::EntityWorldMut;
use bevy::prelude::*;
use super::state::{
    BRICK_ANGULAR_DAMPING, BRICK_LINEAR_DAMPING, PhysicsAttached, PhysicsSimulationAction,
    PhysicsSimulationState, TransformBackup,
};

#[derive(Component)]
pub(crate) struct AppliedMeshCollider(MeshComponent);

#[derive(Component)]
pub(crate) struct AppliedLocalColliderScale(Vec3);

pub(crate) fn detach_stale_mesh_colliders(
    mut commands: Commands,
    colliders: Query<(Entity, &AppliedMeshCollider, Option<&MeshComponent>)>,
) {
    for (entity, applied, mesh) in &colliders {
        if mesh != Some(&applied.0) {
            detach_brick_physics(&mut commands, entity);
            if mesh.is_none() {
                commands.entity(entity).remove::<TransformBackup>();
            }
        }
    }
}

pub(crate) fn sanitize_brick_transform(transform: &Transform) -> Transform {
    let mut out = *transform;
    if !out.translation.is_finite() {
        out.translation = Vec3::ZERO;
    }
    out.scale = sanitize_brick_scale(out.scale);
    if !out.rotation.is_finite()
        || out.rotation.length_squared() < 1e-6
        || !out.rotation.length_squared().is_finite()
    {
        out.rotation = Quat::IDENTITY;
    } else {
        out.rotation = out.rotation.normalize();
    }
    out
}

fn sanitize_brick_scale(scale: Vec3) -> Vec3 {
    if scale.is_finite() {
        scale.max(Vec3::splat(0.01))
    } else {
        Vec3::ONE
    }
}

pub(crate) fn physics_components_ready(
    is_brick: bool,
    shape_opt: Option<&crate::common::game::bricks::components::BrickShapeComponent>,
    phys_opt: Option<&crate::common::game::bricks::components::BrickPhysics>,
    mesh_comp_opt: Option<&MeshComponent>,
) -> bool {
    if phys_opt.is_none() {
        return false;
    }
    if is_brick {
        if shape_opt.is_none() {
            return false;
        }
    } else if mesh_comp_opt.is_none() {
        return false;
    }
    true
}

pub(crate) fn attach_brick_physics(
    commands: &mut Commands,
    entity: Entity,
    transform: &Transform,
    client_mode: bool,
    is_brick: bool,
    shape_opt: Option<&crate::common::game::bricks::components::BrickShapeComponent>,
    phys_opt: Option<&crate::common::game::bricks::components::BrickPhysics>,
    mesh3d_opt: Option<&Mesh3d>,
    mesh_assets: Option<&Assets<Mesh>>,
    mesh_comp_opt: Option<&MeshComponent>,
    collider_cache: Option<&MeshAssetCache>,
) -> bool {
    let transform = sanitize_brick_transform(transform);
    let scale = transform.scale;

    let (enabled, bounciness, player_can_collide, friction, gravity_scale, mass) =
        if let Some(phys) = phys_opt {
            let bounciness = if phys.bounciness.is_finite() {
                phys.bounciness.clamp(0.0, 1.0)
            } else {
                0.0
            };
            let friction = if phys.friction.is_finite() && phys.friction >= 0.0 {
                phys.friction.min(10.0)
            } else {
                0.3
            };
            let gravity_scale = if phys.gravity_scale.is_finite() {
                phys.gravity_scale
            } else {
                1.0
            };
            let mass = if phys.mass.is_finite() && phys.mass > 0.0 {
                phys.mass
            } else {
                1.0
            };
            (
                phys.enabled,
                bounciness,
                phys.player_can_collide,
                friction,
                gravity_scale,
                mass,
            )
        } else {
            (true, 0.0, true, 0.3, 1.0, 1.0)
        };

    let mut collider = if is_brick {
        let shape = shape_opt
            .map(|s| s.shape)
            .unwrap_or(crate::common::game::bricks::components::BrickShape::Block);
        Some(
            crate::common::game::bricks::brick_collider_for_shape(shape),
        )
    } else if let Some(mesh_comp) = mesh_comp_opt {
        let Some(cache) = collider_cache else {
            return false;
        };
        let colliders = if enabled {
            &cache.dynamic_colliders
        } else {
            &cache.colliders
        };
        match colliders.get(&(mesh_comp.asset_id, mesh_comp.normalize)) {
            Some(collider) => Some(collider.clone()),
            None => return false,
        }
    } else if let Some(mesh3d) = mesh3d_opt {
        match mesh_assets.and_then(|assets| assets.get(mesh3d)) {
            Some(mesh) => match Collider::trimesh_from_mesh(mesh) {
                Some(collider) => Some(collider),
                None => return false,
            },
            None => return false,
        }
    } else {
        let shape = shape_opt
            .map(|s| s.shape)
            .unwrap_or(crate::common::game::bricks::components::BrickShape::Block);
        Some(
            crate::common::game::bricks::brick_collider_for_shape(shape),
        )
    };
    collider.as_mut().unwrap().set_scale(scale, 32);

    let layers = if player_can_collide {
        CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF)
    } else {
        CollisionLayers::from_bits(0b0100, 0xFFFF_FFFD)
    };

    let client_body_type = if client_mode {
        RigidBody::Static
    } else {
        RigidBody::Dynamic
    };

    if enabled {
        commands.entity(entity).insert((
            transform,
            client_body_type,
            collider.unwrap(),
            Friction::new(friction),
            Restitution::new(bounciness),
            GravityScale(gravity_scale),
            Mass(mass),
            LinearDamping(BRICK_LINEAR_DAMPING),
            AngularDamping(BRICK_ANGULAR_DAMPING),
            SleepThreshold {
                linear: 0.25,
                angular: 0.35,
            },
            layers,
            PhysicsAttached,
            AppliedLocalColliderScale(scale),
        ));
    } else {
        commands.entity(entity).insert((
            transform,
            RigidBody::Static,
            collider.unwrap(),
            Friction::new(friction),
            Restitution::new(0.0),
            layers,
            PhysicsAttached,
            AppliedLocalColliderScale(scale),
        ));
    }
    if let Some(mesh) = mesh_comp_opt.filter(|_| !is_brick) {
        commands.entity(entity).insert(AppliedMeshCollider(*mesh));
    }
    true
}

type BrickPhysicsBody = (
    RigidBody,
    Collider,
    Friction,
    Restitution,
    Mass,
    LinearVelocity,
    AngularVelocity,
    GravityScale,
    CollisionLayers,
    LinearDamping,
    AngularDamping,
    SleepingDisabled,
    SleepThreshold,
    PhysicsAttached,
    AppliedLocalColliderScale,
);

pub(crate) fn detach_brick_physics(commands: &mut Commands, entity: Entity) {
    commands.entity(entity).remove::<(BrickPhysicsBody, AppliedMeshCollider)>();
}

pub(crate) fn clear_tool_part_physics(entity: &mut EntityWorldMut) {
    entity.remove::<(BrickPhysicsBody, AppliedMeshCollider, Position, Rotation, TransformBackup)>();
}

pub(crate) fn handle_physics_simulation_actions(
    mut actions: MessageReader<PhysicsSimulationAction>,
    mut state: ResMut<PhysicsSimulationState>,
    mut time_physics: ResMut<Time<Physics>>,
    mut commands: Commands,
    playtest: Option<Res<crate::client::PlaytestState>>,
    bricks_query: Query<
        (
            Entity,
            &Transform,
            Option<&crate::common::game::bricks::components::Brick>,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
            Option<&crate::common::game::bricks::components::BrickPhysics>,
            Option<&TransformBackup>,
            Option<&Mesh3d>,
            Option<&MeshComponent>,
        ),
        (
            Or<(
                With<crate::common::game::bricks::components::Brick>,
                With<MeshComponent>,
            )>,
            Without<DetachedInstance>,
        ),
    >,
    mesh_assets: Res<Assets<Mesh>>,
    mesh_cache: Res<MeshAssetCache>,
) {
    let client_mode = crate::client::is_playtesting(playtest);
    for action in actions.read() {
        match *action {
            PhysicsSimulationAction::Play => {
                if *state == PhysicsSimulationState::Stopped {
                    *state = PhysicsSimulationState::Running;
                    time_physics.unpause();

                    for (
                        entity,
                        transform,
                        brick_opt,
                        shape_opt,
                        phys_opt,
                        backup,
                        mesh3d_opt,
                        mesh_comp_opt,
                    ) in &bricks_query
                    {
                        if !physics_components_ready(
                            brick_opt.is_some(),
                            shape_opt,
                            phys_opt,
                            mesh_comp_opt,
                        ) {
                            continue;
                        }
                        if attach_brick_physics(
                            &mut commands,
                            entity,
                            transform,
                            client_mode,
                            brick_opt.is_some(),
                            shape_opt,
                            phys_opt,
                            mesh3d_opt,
                            Some(&mesh_assets),
                            mesh_comp_opt,
                            Some(&mesh_cache),
                        ) {
                            if backup.is_none() {
                                commands.entity(entity).insert(TransformBackup(*transform));
                            }
                        }
                    }
                }
            }
            PhysicsSimulationAction::Stop => {
                if *state == PhysicsSimulationState::Running {
                    *state = PhysicsSimulationState::Stopped;
                    time_physics.pause();

                    for (entity, _, _, _, _, backup, _, _) in &bricks_query {
                        if let Some(backup_val) = backup {
                            commands.entity(entity).insert(backup_val.0);
                            commands.entity(entity).remove::<TransformBackup>();
                        }
                        detach_brick_physics(&mut commands, entity);
                    }
                }
            }
            PhysicsSimulationAction::Replay => {
                if *state == PhysicsSimulationState::Running {
                    *state = PhysicsSimulationState::Stopped;
                    time_physics.pause();
                }

                for (
                    entity,
                    transform,
                    brick_opt,
                    shape_opt,
                    phys_opt,
                    backup,
                    mesh3d_opt,
                    mesh_comp_opt,
                ) in &bricks_query
                {
                    if let Some(backup_val) = backup {
                        commands.entity(entity).insert(backup_val.0);
                    } else {
                        commands.entity(entity).insert(TransformBackup(*transform));
                    }
                    detach_brick_physics(&mut commands, entity);
                    if !attach_brick_physics(
                        &mut commands,
                        entity,
                        transform,
                        client_mode,
                        brick_opt.is_some(),
                        shape_opt,
                        phys_opt,
                        mesh3d_opt,
                        Some(&mesh_assets),
                        mesh_comp_opt,
                        Some(&mesh_cache),
                    ) {
                        commands.entity(entity).remove::<TransformBackup>();
                    }
                }

                *state = PhysicsSimulationState::Running;
                time_physics.unpause();
            }
        }
    }
}

pub(crate) fn handle_newly_spawned_bricks(
    mut commands: Commands,
    state: Res<PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    mesh_assets: Res<Assets<Mesh>>,
    mesh_cache: Res<MeshAssetCache>,
    query: Query<
        (
            Entity,
            &Transform,
            Option<&crate::common::game::bricks::components::Brick>,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
            Option<&crate::common::game::bricks::components::BrickPhysics>,
            Option<&Mesh3d>,
            Option<&MeshComponent>,
            Has<TransformBackup>,
        ),
        (
            Or<(
                With<crate::common::game::bricks::components::Brick>,
                With<MeshComponent>,
            )>,
            Without<PhysicsAttached>,
            Without<DetachedInstance>,
        ),
    >,
) {
    if *state == PhysicsSimulationState::Running {
        let client_mode = crate::client::is_playtesting(playtest);
        for (entity, transform, brick_opt, shape_opt, phys_opt, mesh3d_opt, mesh_comp_opt, has_backup) in
            &query
        {
            if !physics_components_ready(
                brick_opt.is_some(),
                shape_opt,
                phys_opt,
                mesh_comp_opt,
            ) {
                continue;
            }
            if attach_brick_physics(
                &mut commands,
                entity,
                transform,
                client_mode,
                brick_opt.is_some(),
                shape_opt,
                phys_opt,
                mesh3d_opt,
                Some(&mesh_assets),
                mesh_comp_opt,
                Some(&mesh_cache),
            ) && !has_backup {
                commands
                    .entity(entity)
                    .insert(TransformBackup(sanitize_brick_transform(transform)));
            }
        }
    }
}

pub(crate) fn sync_brick_physics_after_changes(
    mut commands: Commands,
    state: Res<PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    mesh_assets: Res<Assets<Mesh>>,
    mesh_cache: Res<MeshAssetCache>,
    query: Query<
        (
            Entity,
            &Transform,
            Option<&crate::common::game::bricks::components::Brick>,
            Option<bevy::ecs::change_detection::Ref<
                crate::common::game::bricks::components::BrickShapeComponent,
            >>,
            Option<bevy::ecs::change_detection::Ref<
                crate::common::game::bricks::components::BrickPhysics,
            >>,
            Option<&Mesh3d>,
            Option<&MeshComponent>,
            &AppliedLocalColliderScale,
        ),
        (
            Or<(
                With<crate::common::game::bricks::components::Brick>,
                With<MeshComponent>,
            )>,
            With<PhysicsAttached>,
            With<Collider>,
            Without<DetachedInstance>,
            Or<(
                Changed<Transform>,
                Changed<crate::common::game::bricks::components::BrickShapeComponent>,
                Changed<crate::common::game::bricks::components::BrickPhysics>,
            )>,
        ),
    >,
) {
    if *state != PhysicsSimulationState::Running {
        return;
    }
    let client_mode = crate::client::is_playtesting(playtest);
    for (
        entity,
        transform,
        brick_opt,
        shape_ref_opt,
        phys_ref_opt,
        mesh3d_opt,
        mesh_comp_opt,
        applied_scale,
    ) in &query
    {
        let shape_opt = shape_ref_opt.as_ref().map(|r| &**r);
        let phys_opt = phys_ref_opt.as_ref().map(|r| &**r);
        if !physics_components_ready(
            brick_opt.is_some(),
            shape_opt,
            phys_opt,
            mesh_comp_opt,
        ) {
            continue;
        }
        let shape_changed = shape_ref_opt
            .as_ref()
            .map(|r| r.is_changed())
            .unwrap_or(false);
        let phys_changed = phys_ref_opt
            .as_ref()
            .map(|r| r.is_changed())
            .unwrap_or(false);
        let needs_update = shape_changed
            || phys_changed
            || (applied_scale.0 - sanitize_brick_scale(transform.scale)).length_squared() > 1e-6;
        if !needs_update {
            continue;
        }
        if attach_brick_physics(
            &mut commands,
            entity,
            transform,
            client_mode,
            brick_opt.is_some(),
            shape_opt,
            phys_opt,
            mesh3d_opt,
            Some(&mesh_assets),
            mesh_comp_opt,
            Some(&mesh_cache),
        ) {
            let phys = phys_opt.expect("checked above");
            let becomes_static =
                !phys.enabled || (phys.enabled && client_mode);
            if becomes_static {
                commands.entity(entity).remove::<(
                    LinearVelocity,
                    AngularVelocity,
                )>();
            }
        }
    }
}
