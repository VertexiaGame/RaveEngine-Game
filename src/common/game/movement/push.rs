use super::state::PlayerMovementPlan;
use super::tuning::*;
use crate::common::net::player_life::PlayerLife;
use avian3d::collision::contact_types::ContactPair;
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::collections::HashSet;

#[derive(Default, Resource)]
pub(crate) struct OccludedPlayerContacts(HashSet<u32>);

#[derive(SystemParam)]
pub(crate) struct PlayerContactHooks<'w> {
    occluded: Res<'w, OccludedPlayerContacts>,
}

impl CollisionHooks for PlayerContactHooks<'_> {
    fn modify_contacts(&self, pair: &mut ContactPair, _: &mut Commands) -> bool {
        !self.occluded.0.contains(&pair.contact_id.0)
    }
}

pub(crate) fn find_occluded_player_contacts(
    players: Query<(Entity, &Position, &CollisionLayers), (With<PlayerMovementPlan>, Without<ColliderDisabled>)>,
    bodies: Query<&RigidBody>,
    colliders: Query<(&Position, &Rotation, &Collider, &CollisionLayers, Has<Sensor>)>,
    spatial: SpatialQuery,
    contacts: Res<ContactGraph>,
    mut occluded: ResMut<OccludedPlayerContacts>,
) {
    occluded.0.clear();
    for (player, position, layers) in &players {
        let filter = SpatialQueryFilter::from_mask(layers.filters);
        let origin = position.0;
        for pair in contacts.contact_pairs_with(player) {
            let (target_body, target) = if pair.collider1 == player {
                (pair.body2, pair.collider2)
            } else {
                (pair.body1, pair.collider1)
            };
            if !target_body.is_some_and(|body| bodies.get(body).is_ok_and(RigidBody::is_dynamic)) {
                continue;
            }
            let Ok((position, rotation, collider, _, false)) = colliders.get(target) else {
                continue;
            };
            let (surface, _) = collider.project_point(*position, *rotation, origin, true);
            let offset = surface - origin;
            let Ok(direction) = Dir3::new(offset) else {
                continue;
            };
            let blocker = spatial.cast_ray_predicate(
                origin,
                direction,
                offset.length(),
                true,
                &filter,
                &|entity| {
                    entity != player
                        && entity != target
                        && colliders.get(entity).is_ok_and(|(_, _, _, other_layers, sensor)| {
                            !sensor && layers.interacts_with(*other_layers)
                        })
                },
            );
            if blocker.is_some() {
                occluded.0.insert(pair.contact_id.0);
            }
        }
    }
}

pub(crate) fn push_collided_dynamic_bodies(
    players: Query<(&Position, &PlayerMovementPlan, &CollidingEntities, Option<&PlayerLife>), Without<ColliderDisabled>>,
    mut bodies: Query<
        (
            &Position,
            &Rotation,
            &RigidBody,
            &mut LinearVelocity,
            &mut AngularVelocity,
            &ComputedMass,
            &Collider,
        ),
        Without<PlayerMovementPlan>,
    >,
    time: Res<Time<Physics>>,
) {
    let dt = time.delta_secs();
    if !dt.is_finite() || dt <= 0.0 {
        return;
    }
    for (position, plan, colliding_entities, life) in &players {
        if life.is_some_and(|life| !life.is_alive()) {
            continue;
        }
        let player_position = position.0;
        let player_horizontal_velocity = plan.velocity.xz();
        let push_speed = player_horizontal_velocity.length();
        if !push_speed.is_finite() || push_speed < 0.1 {
            continue;
        }
        let push_dir = player_horizontal_velocity / push_speed;
        if !push_dir.is_finite() {
            continue;
        }
        let player_feet_y = player_position.y - PLAYER_HALF_HEIGHT;
        for &other in colliding_entities.0.iter() {
            let Ok((body_position, body_rotation, body, mut lin_vel, mut ang_vel, mass, collider)) =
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
                .aabb(body_position.0, body_rotation.0)
                .max
                .y;
            if body_top <= player_feet_y + MAX_STEP_HEIGHT + 0.01 {
                continue;
            }
            let to_body = body_position.0.xz() - player_position.xz();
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
}
