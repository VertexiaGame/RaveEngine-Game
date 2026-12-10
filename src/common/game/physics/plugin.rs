use avian3d::prelude::*;
use bevy::ecs::system::{SystemParam, lifetimeless::Read};
use bevy::prelude::*;
use super::bricks::{
    detach_stale_mesh_colliders, handle_newly_spawned_bricks, handle_physics_simulation_actions,
    sync_brick_physics_after_changes,
};
use super::sanitize::{sanitize_physics_state, setup_physics};
use super::state::{PhysicsSimulationAction, PhysicsSimulationState, SurfaceVelocity};

#[derive(SystemParam)]
struct SurfaceVelocityHooks<'w, 's> {
    bodies: Query<'w, 's, (Read<RigidBody>, Option<Read<SurfaceVelocity>>)>,
}

impl CollisionHooks for SurfaceVelocityHooks<'_, '_> {
    fn modify_contacts(&self, contacts: &mut ContactPair, _: &mut Commands) -> bool {
        let Ok([(body1, velocity1), (body2, velocity2)]) = self.bodies.get_many([
            contacts.body1.unwrap_or(contacts.collider1),
            contacts.body2.unwrap_or(contacts.collider2),
        ]) else {
            return true;
        };
        let velocity = match (body1, velocity1, body2, velocity2) {
            (RigidBody::Static, Some(velocity), RigidBody::Dynamic, _) => -velocity.0,
            (RigidBody::Dynamic, _, RigidBody::Static, Some(velocity)) => velocity.0,
            _ => return true,
        };
        for manifold in &mut contacts.manifolds {
            manifold.tangent_velocity = velocity.reject_from_normalized(manifold.normal);
        }
        true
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
            .add_plugins(PhysicsPlugins::default().with_collision_hooks::<SurfaceVelocityHooks>())
            .insert_resource(Gravity(Vec3::new(0.0, -186.9 * 0.28, 0.0)))
            .init_resource::<PhysicsSimulationState>()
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
                    sanitize_physics_state.in_set(PhysicsStepSystems::Finalize),
                ),
            );
    }
}
