use crate::common::game::movement::{
    OccludedPlayerContacts, PlayerContactHooks, find_occluded_player_contacts,
    push_collided_dynamic_bodies,
};
use avian3d::collision::contact_types::ContactId;
use avian3d::prelude::*;
use bevy::prelude::*;
use super::bricks::{
    detach_stale_mesh_colliders, handle_newly_spawned_bricks, handle_physics_simulation_actions,
    sync_brick_physics_after_changes,
};
use super::sanitize::{sanitize_physics_state, setup_physics};
use super::state::{PhysicsSimulationAction, PhysicsSimulationState, SurfaceVelocity};

fn apply_surface_velocities(
    surfaces: Query<(Entity, &SurfaceVelocity, &RigidBody, &RigidBodyColliders)>,
    bodies: Query<&RigidBody>,
    mut contacts: ResMut<ContactGraph>,
    mut updates: Local<Vec<(ContactId, Vec3)>>,
) {
    for (surface, velocity, body, colliders) in &surfaces {
        if !body.is_static() || velocity.0 == Vec3::ZERO {
            continue;
        }
        for collider in colliders.iter() {
            for contact in contacts.contact_pairs_with(collider) {
                if !contact.is_touching() || !contact.generates_constraints() {
                    continue;
                }
                let (other, tangent_velocity) = if contact.body1 == Some(surface) {
                    (contact.body2, -velocity.0)
                } else {
                    (contact.body1, velocity.0)
                };
                if other.is_some_and(|entity| bodies.get(entity).is_ok_and(RigidBody::is_dynamic)) {
                    updates.push((contact.contact_id, tangent_velocity));
                }
            }
        }
    }

    for (id, velocity) in updates.drain(..) {
        if let Some((_, contact)) = contacts.get_mut_by_id(id) {
            for manifold in &mut contact.manifolds {
                manifold.tangent_velocity = velocity.reject_from_normalized(manifold.normal);
            }
        }
    }
}

fn wake_bodies_on_moving_surfaces(
    surfaces: Query<(Entity, &SurfaceVelocity, &RigidBody), Changed<SurfaceVelocity>>,
    contacts: Res<ContactGraph>,
    sleeping: Query<(), With<Sleeping>>,
    mut commands: Commands,
) {
    use avian3d::dynamics::solver::islands::WakeBody;

    for (surface, velocity, body) in &surfaces {
        if !body.is_static() || velocity.0 == Vec3::ZERO {
            continue;
        }
        for contact in contacts.contact_pairs_with(surface) {
            if contact.is_touching() && contact.generates_constraints() {
                let other = if contact.body1 == Some(surface) {
                    contact.body2
                } else {
                    contact.body1
                };
                if let Some(other) = other.filter(|&body| sleeping.contains(body)) {
                    commands.queue(WakeBody(other));
                }
            }
        }
    }
}

pub struct PhysicsSimulationPlugin;

impl Plugin for PhysicsSimulationPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(PhysicsLengthUnit(0.28))
            .insert_resource(avian3d::dynamics::solver::SolverConfig {
                max_overlap_solve_speed: 16.0,
                restitution_iterations: 2,
                ..default()
            })
            .add_plugins(PhysicsPlugins::default().with_collision_hooks::<PlayerContactHooks>())
            .insert_resource(Gravity(Vec3::new(0.0, -186.9 * 0.28, 0.0)))
            .init_resource::<PhysicsSimulationState>()
            .init_resource::<OccludedPlayerContacts>()
            .add_message::<PhysicsSimulationAction>()
            .add_systems(Startup, setup_physics)
            .add_systems(
                Update,
                (
                    handle_physics_simulation_actions,
                    handle_newly_spawned_bricks
                        .after(crate::common::game::assets::meshes::apply_cached_meshes),
                    sync_brick_physics_after_changes,
                    detach_stale_mesh_colliders
                        .after(handle_newly_spawned_bricks)
                        .after(sync_brick_physics_after_changes),
                ),
            )
            .add_systems(
                PhysicsSchedule,
                (
                    wake_bodies_on_moving_surfaces
                        .after(PhysicsStepSystems::First)
                        .before(PhysicsStepSystems::BroadPhase),
                    find_occluded_player_contacts
                        .after(PhysicsStepSystems::BroadPhase)
                        .before(PhysicsStepSystems::NarrowPhase),
                    push_collided_dynamic_bodies
                        .after(PhysicsStepSystems::NarrowPhase)
                        .before(PhysicsStepSystems::Solver),
                    apply_surface_velocities
                        .after(PhysicsStepSystems::NarrowPhase)
                        .before(PhysicsStepSystems::Solver),
                    sanitize_physics_state.in_set(PhysicsStepSystems::Finalize),
                ),
            );
    }
}
