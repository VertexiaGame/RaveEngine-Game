use avian3d::prelude::*;
use bevy::prelude::*;
use super::bricks::{
    handle_newly_spawned_bricks, handle_physics_simulation_actions,
    sync_brick_physics_after_changes,
};
use super::sanitize::{sanitize_physics_state, setup_physics};
use super::state::{PhysicsSimulationAction, PhysicsSimulationState};

pub struct PhysicsSimulationPlugin;

impl Plugin for PhysicsSimulationPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(PhysicsLengthUnit(0.28))
            .insert_resource(avian3d::dynamics::solver::SolverConfig {
                max_overlap_solve_speed: 16.0,
                restitution_iterations: 2,
                ..default()
            })
            .add_plugins(PhysicsPlugins::default())
            .insert_resource(Gravity(Vec3::new(0.0, -186.9 * 0.28, 0.0)))
            .init_resource::<PhysicsSimulationState>()
            .add_message::<PhysicsSimulationAction>()
            .add_systems(Startup, setup_physics)
            .add_systems(
                Update,
                (
                    handle_physics_simulation_actions,
                    handle_newly_spawned_bricks,
                    sync_brick_physics_after_changes,
                ),
            )
            .add_systems(
                PhysicsSchedule,
                sanitize_physics_state.in_set(PhysicsStepSystems::Finalize),
            );
    }
}
