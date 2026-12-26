use super::movement::gravity_scale_for_avian;
use crate::common::net::components::{Player, PlayerGravityOverride};
use crate::studio::tools::{PlayersService, SHARED_PLAYERS_SERVICE};
use avian3d::prelude::*;
use bevy::prelude::*;

pub(crate) fn sync_players_service_properties(
    mut last_service: Local<PlayersService>,
    gravity: Res<Gravity>,
    mut query: Query<(
        &mut Player,
        &mut Friction,
        &mut Restitution,
        &mut GravityScale,
        Has<PlayerGravityOverride>,
    )>,
) {
    let Ok(shared) = SHARED_PLAYERS_SERVICE.read() else {
        return;
    };
    let service_changed = *shared != *last_service;
    if !service_changed && !gravity.is_changed() {
        return;
    }

    let current_service = shared.clone();
    drop(shared);
    let effective_gravity = current_service.gravity_for_world(gravity.0);
    let world_gravity_mag = gravity.0.y.abs();

    for (mut player, mut friction, mut restitution, mut gravity_scale, gravity_override) in
        &mut query
    {
        if !gravity_override && player.gravity != effective_gravity {
            player.gravity = effective_gravity;
        }
        gravity_scale.set_if_neq(GravityScale(gravity_scale_for_avian(
            player.gravity,
            world_gravity_mag,
        )));
        if service_changed {
            if player.speed != current_service.speed {
                player.speed = current_service.speed;
            }
            if player.jump_power != current_service.jump_power {
                player.jump_power = current_service.jump_power;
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
        }
    }
    *last_service = current_service;
}
