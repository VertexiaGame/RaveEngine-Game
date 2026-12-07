use super::components::*;
use crate::common::game::movement::{
    ClientMoveClaim, MoveValidationConfig, PlayerMovementPlan, VALIDATION_VIOLATION_LOG_THRESHOLD,
    ValidatedMove, validate_client_move,
};
use crate::common::net::components::{NetworkTransform, Player};
use crate::common::net::messages::PlayerMoveMessage;
use crate::common::net::player_life::PlayerLife;
use crate::server::ClientPlayerMap;
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use std::time::Instant;

pub fn gravity_scale_for_avian(player_gravity: f32, world_gravity_mag: f32) -> f32 {
    if world_gravity_mag > f32::EPSILON {
        player_gravity / world_gravity_mag
    } else {
        1.0
    }
}

pub(crate) fn teleport_player(world: &mut World, entity: Entity, destination: Vec3) {
    let mut player = world.entity_mut(entity);

    if let Some(mut transform) = player.get_mut::<Transform>() {
        transform.translation = destination;
    }
    player.insert((Position(destination), LinearVelocity::ZERO)); // move the physics body and clear its velocity

    if let Some(mut plan) = player.get_mut::<PlayerMovementPlan>() {
        *plan = PlayerMovementPlan::default(); // drop movement queued before the teleport
    }
    if let Some(mut network) = player.get_mut::<NetworkTransform>() {
        network.translation = destination;
        network.velocity = Vec3::ZERO;
        network.teleport_epoch = network.teleport_epoch.wrapping_add(1);
    }
    if let Some(mut state) = player.get_mut::<ServerMoveState>() {
        let last = state.last;

        // validate the next move from the new position
        state.last = Some(ValidatedMove {
            position: destination,
            velocity: Vec3::ZERO,
            grounded: false,
            yaw: last.map_or(0.0, |movement| movement.yaw),
            in_first_person: last.is_some_and(|movement| movement.in_first_person),
            in_shift_lock: last.is_some_and(|movement| movement.in_shift_lock),
            accepted: true,
        });
        state.last_move_at = Some(Instant::now());
        state.budget = 0.0;
    }
}

pub fn handle_player_moves(
    mut receivers: Query<(Entity, &RemoteId, &mut MessageReceiver<PlayerMoveMessage>)>,
    player_map: Res<ClientPlayerMap>,
    mut players: Query<(
        &Player,
        &PlayerLife,
        &NetworkTransform,
        &mut ServerMoveState,
        &mut PlayerMovementPlan,
    )>,
) {
    let now = Instant::now();
    for (client_entity, remote_id, mut receiver) in receivers.iter_mut() {
        let client_id = remote_id.0.to_bits();
        let mut last_message: Option<PlayerMoveMessage> = None;
        for message in receiver.receive() {
            last_message = Some(message);
        }
        let Some(message) = last_message else {
            continue;
        };

        let Some(&player_entity) = player_map.0.get(&client_id) else {
            warn!(
                "handle_player_moves: No player entity found for client_id: {} / entity: {:?}",
                client_id, client_entity
            );
            continue;
        };

        let Ok((player, life, network, mut state, mut plan)) = players.get_mut(player_entity) else {
            continue;
        };
        if !life.accepts_input(message.generation) {
            continue;
        }

        // ignore moves sent before the client teleported
        if message.teleport_epoch != network.teleport_epoch {
            continue;
        }

        let dt = state
            .last_move_at
            .map(|at| now.duration_since(at).as_secs_f32())
            .unwrap_or(0.0);
        state.last_move_at = Some(now);

        let config = MoveValidationConfig::new(
            player
                .speed
                .max(crate::common::game::movement::HARD_SPEED_LIMIT),
            crate::common::game::movement::MAX_FALL_SPEED,
            player.jump_power,
            player.gravity,
        );

        let last = state.last;
        let validated = validate_client_move(
            last.as_ref(),
            ClientMoveClaim {
                position: message.position,
                velocity: message.velocity,
                grounded: message.grounded,
                yaw: message.yaw,
                in_first_person: message.in_first_person,
                in_shift_lock: message.in_shift_lock,
            },
            dt,
            &config,
            &mut state.budget,
        );

        if !validated.accepted {
            state.violations += 1;
            if state.violations % VALIDATION_VIOLATION_LOG_THRESHOLD == 0 {
                warn!(
                    "Client {} move rejected ({} violations): claimed pos {:?} / vel {:?}, applied {:?} / {:?}",
                    client_id,
                    state.violations,
                    message.position,
                    message.velocity,
                    validated.position,
                    validated.velocity
                );
            }
        }
        state.last = Some(validated);

        plan.velocity = validated.velocity;
        plan.position_xz = Some(Vec2::new(validated.position.x, validated.position.z));
        plan.position_y = Some(validated.position.y);
        plan.grounded = validated.grounded;
        plan.rotation = server_rotation_from_move(&validated);
    }
}

pub(crate) fn server_rotation_from_move(move_: &ValidatedMove) -> Option<Quat> {
    if move_.in_first_person || move_.in_shift_lock {
        Some(Quat::from_rotation_y(move_.yaw + std::f32::consts::PI))
    } else {
        let horizontal = Vec2::new(move_.velocity.x, move_.velocity.z);
        if horizontal.length() > 0.1 {
            let target_angle = horizontal.y.atan2(horizontal.x);
            Some(Quat::from_rotation_y(
                -target_angle + std::f32::consts::FRAC_PI_2,
            ))
        } else {
            None
        }
    }
}

pub fn apply_player_movement(
    mut players: Query<(
        &mut Position,
        &mut Rotation,
        &mut LinearVelocity,
        &mut Transform,
        &crate::common::game::movement::PlayerMovementPlan,
        &CollidingEntities,
        &PlayerLife,
    )>,
    mut dynamic_bodies: Query<
        (
            Entity,
            &Transform,
            &RigidBody,
            &mut LinearVelocity,
            &mut AngularVelocity,
            &ComputedMass,
            &Collider,
        ),
        Without<crate::common::game::movement::PlayerMovementPlan>,
    >,
    time: Res<Time<Physics>>,
) {
    for (mut position, mut rotation, mut lin_vel, mut transform, plan, colliding, life) in &mut players {
        if !life.is_alive() {
            continue;
        }
        lin_vel.0 = plan.velocity;
        if let Some(xz) = plan.position_xz {
            position.0.x = xz.x;
            position.0.z = xz.y;
        }
        if let Some(y) = plan.position_y {
            position.0.y = y;
        }
        if let Some(target_rotation) = plan.rotation {
            transform.rotation = target_rotation;
            rotation.0 = target_rotation;
        }
        crate::common::game::movement::push_collided_dynamic_bodies(
            position.0,
            Vec2::new(plan.velocity.x, plan.velocity.z),
            colliding,
            &mut dynamic_bodies,
            time.delta_secs(),
        );
    }
}
