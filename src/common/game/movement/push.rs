use super::state::*;
use super::tuning::*;
use avian3d::prelude::{
    AngularVelocity, Collider, CollidingEntities, ComputedMass, LinearVelocity, MoveAndSlide,
    MoveAndSlideConfig, MoveAndSlideHitData, MoveAndSlideHitResponse, RigidBody, SimpleCollider,
    SpatialQueryFilter,
};
use bevy::ecs::query::QueryFilter;
use bevy::prelude::*;

pub fn push_collided_dynamic_bodies<F: QueryFilter>(
    player_position: Vec3,
    player_horizontal_velocity: Vec2,
    colliding_entities: &CollidingEntities,
    bodies: &mut Query<
        (
            Entity,
            &Transform,
            &RigidBody,
            &mut LinearVelocity,
            &mut AngularVelocity,
            &ComputedMass,
            &Collider,
        ),
        F,
    >,
    dt: f32,
) {
    if !dt.is_finite() || dt <= 0.0 {
        return;
    }
    let push_speed = player_horizontal_velocity.length();
    if !push_speed.is_finite() || push_speed < 0.1 {
        return;
    }
    let push_dir = player_horizontal_velocity / push_speed;
    if !push_dir.is_finite() {
        return;
    }
    let player_feet_y = player_position.y - PLAYER_HALF_HEIGHT;
    for &other in colliding_entities.0.iter() {
        let Ok((_, body_transform, body, mut lin_vel, mut ang_vel, mass, collider)) =
            bodies.get_mut(other)
        else {
            continue;
        };
        if !body.is_dynamic() {
            continue;
        }
        let mass_value = mass.value();
        if !mass_value.is_finite() || mass_value < 1e-4 {
            continue;
        }
        let body_top = collider
            .aabb(body_transform.translation, body_transform.rotation)
            .max
            .y;
        if body_top <= player_feet_y + MAX_STEP_HEIGHT + 0.01 {
            continue;
        }
        let to_body = body_transform.translation.xz() - player_position.xz();
        if to_body.length_squared() < 1e-8 {
            continue;
        }
        let facing_dot = to_body.normalize_or_zero().dot(push_dir);
        if !facing_dot.is_finite() || facing_dot < PUSH_FACING_MIN_DOT {
            continue;
        }
        let old_horizontal = lin_vel.0.xz();
        if !old_horizontal.is_finite() {
            continue;
        }
        let along = old_horizontal.dot(push_dir);
        let facing_strength = 0.4 + 0.6 * facing_dot.clamp(0.0, 1.0);
        if along < push_speed {
            let acceleration =
                (PUSH_FORCE / mass_value.max(f32::EPSILON)).min(MAX_PUSH_ACCEL) * facing_strength;
            let new_along = (along + acceleration * dt).min(push_speed);
            let new_horizontal = push_dir * new_along + (old_horizontal - push_dir * along);
            if new_horizontal.is_finite() {
                lin_vel.0.x = new_horizontal.x;
                lin_vel.0.z = new_horizontal.y;
            }
        }
        let yaw_torque = push_dir.y * to_body.x - push_dir.x * to_body.y;
        if yaw_torque.is_finite() && yaw_torque.abs() > 1e-4 {
            let angular_push =
                (yaw_torque * PUSH_ANGULAR_GAIN * facing_strength / mass_value) * dt;
            let new_yaw = (ang_vel.0.y + angular_push).clamp(
                -PUSH_MAX_ANGULAR_SPEED,
                PUSH_MAX_ANGULAR_SPEED,
            );
            if new_yaw.is_finite() {
                ang_vel.0.y = new_yaw;
            }
        }
    }
}
