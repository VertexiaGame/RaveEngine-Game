use super::components::*;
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

pub const NET_SYNC_POSITION_EPSILON_SQ: f32 = 0.000_001;

pub const NET_SYNC_SCALE_EPSILON_SQ: f32 = 0.000_001;

pub const NET_SYNC_VELOCITY_EPSILON_SQ: f32 = 0.000_1;

pub const NET_SYNC_ROTATION_EPSILON: f32 = 0.002;

pub fn network_transform_needs_sync(
    previous: &NetworkTransform,
    transform: &Transform,
    velocity: Vec3,
) -> bool {
    if previous
        .translation
        .distance_squared(transform.translation)
        > NET_SYNC_POSITION_EPSILON_SQ
    {
        return true;
    }
    if previous.rotation.angle_between(transform.rotation) > NET_SYNC_ROTATION_EPSILON {
        return true;
    }
    if previous.scale.distance_squared(transform.scale) > NET_SYNC_SCALE_EPSILON_SQ {
        return true;
    }
    if previous.velocity.distance_squared(velocity) > NET_SYNC_VELOCITY_EPSILON_SQ {
        return true;
    }
    false
}

pub fn sync_transforms_to_network(
    mut query: Query<
        (&Transform, Option<&LinearVelocity>, &mut NetworkTransform),
        Or<(Changed<Transform>, Changed<LinearVelocity>)>,
    >,
) {
    for (transform, lin_vel_opt, mut net_transform) in &mut query {
        let velocity = lin_vel_opt.map_or(Vec3::ZERO, |v| v.0);
        if !network_transform_needs_sync(&net_transform, transform, velocity) {
            continue;
        }
        net_transform.translation = transform.translation;
        net_transform.rotation = transform.rotation;
        net_transform.scale = transform.scale;
        net_transform.velocity = velocity;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn velocity_only_changes_are_replicated() {
        let mut app = App::new();
        app.add_systems(Update, sync_transforms_to_network);
        let entity = app.world_mut().spawn((
            Transform::default(),
            LinearVelocity::ZERO,
            NetworkTransform {
                translation: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
                velocity: Vec3::ZERO,
                teleport_epoch: 0,
            },
        )).id();
        app.update();
        app.world_mut().get_mut::<LinearVelocity>(entity).unwrap().0 = Vec3::X;
        app.update();
        assert_eq!(app.world().get::<NetworkTransform>(entity).unwrap().velocity, Vec3::X);
    }
}
