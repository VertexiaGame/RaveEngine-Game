use super::state::*;
use super::tuning::*;
use avian3d::prelude::{
    AngularVelocity, Collider, CollidingEntities, ComputedMass, LinearVelocity, MoveAndSlide,
    MoveAndSlideConfig, MoveAndSlideHitData, MoveAndSlideHitResponse, RigidBody, SimpleCollider,
    SpatialQueryFilter,
};
use bevy::ecs::query::QueryFilter;
use bevy::prelude::*;

pub fn validate_client_move(
    previous: Option<&ValidatedMove>,
    claim: ClientMoveClaim,
    dt: f32,
    config: &MoveValidationConfig,
    budget: &mut f32,
) -> ValidatedMove {
    let mut rejected = !claim.position.is_finite() || !claim.velocity.is_finite();
    let mut position = claim.position;
    let mut velocity = claim.velocity;

    if rejected {
        if let Some(prev) = previous {
            position = prev.position;
            velocity = prev.velocity;
        } else {
            position = Vec3::ZERO;
            velocity = Vec3::ZERO;
        }
    }

    let dt = dt.clamp(0.0, VALIDATION_MAX_DT);
    if let Some(prev) = previous {
        if dt > 0.0 {
            let capacity = config.hard_speed_limit + VALIDATION_SUPPORT_ALLOWANCE;
            let horiz_limit = capacity * dt + VALIDATION_HORIZ_GRACE;
            let max_rise =
                (config.jump_power + VALIDATION_RISE_ALLOWANCE) * dt + VALIDATION_VERT_GRACE;
            let max_fall = config.max_fall_speed * dt
                + 0.5 * config.gravity_mag * dt * dt
                + VALIDATION_VERT_GRACE;

            let mut delta = position - prev.position;
            let horiz_len = Vec2::new(delta.x, delta.z).length();

            *budget = (*budget + capacity * dt).min(VALIDATION_BUDGET_MAX);
            *budget -= horiz_len;
            if *budget < -VALIDATION_BUDGET_SLACK {
                let surplus = -*budget - VALIDATION_BUDGET_SLACK;
                let allowed = (horiz_len - surplus).max(0.0);
                if horiz_len > 1e-6 {
                    position.x = prev.position.x + delta.x / horiz_len * allowed;
                    position.z = prev.position.z + delta.z / horiz_len * allowed;
                }
                *budget = -VALIDATION_BUDGET_SLACK;
                rejected = true;
            }

            if position.y > prev.position.y + max_rise {
                position.y = prev.position.y + max_rise;
                rejected = true;
            } else if position.y < prev.position.y - max_fall {
                position.y = prev.position.y - max_fall;
                rejected = true;
            }

            delta = position - prev.position;
            let horiz_len = Vec2::new(delta.x, delta.z).length();
            if horiz_len > horiz_limit {
                let scale = horiz_limit / horiz_len;
                position.x = prev.position.x + delta.x * scale;
                position.z = prev.position.z + delta.z * scale;
                rejected = true;
            }
        }

        let max_horizontal = (config.hard_speed_limit + VALIDATION_SUPPORT_ALLOWANCE)
            * VALIDATION_VELOCITY_TOLERANCE;
        let horiz_velocity = Vec2::new(velocity.x, velocity.z);
        if horiz_velocity.length() > max_horizontal {
            let scale = max_horizontal / horiz_velocity.length();
            velocity.x *= scale;
            velocity.z *= scale;
            rejected = true;
        }
        if velocity.y > config.jump_power * VALIDATION_VELOCITY_TOLERANCE {
            velocity.y = config.jump_power * VALIDATION_VELOCITY_TOLERANCE;
            rejected = true;
        } else if velocity.y < -config.max_fall_speed * VALIDATION_VELOCITY_TOLERANCE {
            velocity.y = -config.max_fall_speed * VALIDATION_VELOCITY_TOLERANCE;
            rejected = true;
        }
    }

    ValidatedMove {
        position,
        velocity,
        grounded: claim.grounded,
        yaw: claim.yaw,
        in_first_person: claim.in_first_person,
        in_shift_lock: claim.in_shift_lock,
        accepted: !rejected,
    }
}
