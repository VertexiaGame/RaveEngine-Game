use super::components::*;
use super::movement::gravity_scale_for_avian;
use crate::common::game::movement::{
    ClientMoveClaim, MoveValidationConfig, PlayerMovementPlan, VALIDATION_VIOLATION_LOG_THRESHOLD,
    ValidatedMove, validate_client_move,
};
use crate::common::net::components::{NetworkTransform, Player};
use crate::common::net::messages::PlayerMoveMessage;
use crate::server::ClientPlayerMap;
use avian3d::prelude::*;
use bevy::prelude::*;
use lightyear::prelude::server::*;
use lightyear::prelude::*;
use std::time::Instant;

pub fn sync_players_service_properties(
    mut last_service: Local<crate::studio::tools::PlayersService>,
    gravity: Res<Gravity>,
    mut query: Query<(
        &mut Player,
        &mut Friction,
        &mut Restitution,
        &mut GravityScale,
    )>,
) {
    let Ok(shared) = crate::studio::tools::SHARED_PLAYERS_SERVICE.read() else {
        return;
    };

    if shared.speed != last_service.speed
        || shared.jump_power != last_service.jump_power
        || shared.gravity != last_service.gravity
        || shared.speed_response != last_service.speed_response
        || shared.friction != last_service.friction
        || shared.bounciness != last_service.bounciness
    {
        let current_service = shared.clone();
        drop(shared);
        let world_gravity_mag = gravity.0.y.abs();
        for (mut player, mut friction, mut restitution, mut gravity_scale) in &mut query {
            if player.speed != current_service.speed {
                player.speed = current_service.speed;
            }
            if player.jump_power != current_service.jump_power {
                player.jump_power = current_service.jump_power;
            }
            if player.gravity != current_service.gravity {
                player.gravity = current_service.gravity;
            }
            if player.speed_response != current_service.speed_response {
                player.speed_response = current_service.speed_response;
            }
            if player.friction != current_service.friction {
                player.friction = current_service.friction;
            }
            if player.bounciness != current_service.bounciness {
                player.bounciness = current_service.bounciness;
            }
            let new_friction = Friction::new(current_service.friction);
            if *friction != new_friction {
                *friction = new_friction;
            }
            let new_restitution = Restitution::new(current_service.bounciness);
            if *restitution != new_restitution {
                *restitution = new_restitution;
            }
            let new_gravity_scale = GravityScale(gravity_scale_for_avian(
                current_service.gravity,
                world_gravity_mag,
            ));
            if *gravity_scale != new_gravity_scale {
                *gravity_scale = new_gravity_scale;
            }
        }
        *last_service = current_service;
    }
}
