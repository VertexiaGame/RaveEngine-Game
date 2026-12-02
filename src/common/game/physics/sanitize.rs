use avian3d::dynamics::rigid_body::sleeping::TimeToSleep;
use avian3d::dynamics::solver::SolverConfig;
use avian3d::dynamics::solver::schedule::SubstepCount;
use avian3d::prelude::*;
use bevy::prelude::*;
use super::state::{
    MAX_PHYSICS_POSITION, MAX_PHYSICS_VELOCITY, PhysicsSimulationState,
    SANITIZE_EVERY_N_STEPS, SERVER_RESTITUTION_ITERATIONS, SERVER_SUBSTEP_COUNT,
    SERVER_TIME_TO_SLEEP,
};

pub(crate) fn sanitize_physics_state(
    mut step: Local<u32>,
    mut bodies: Query<
        (
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut AngularVelocity,
        ),
        Or<(With<SleepingDisabled>, With<GravityScale>)>,
    >,
    mut colliders: Query<&mut Transform, (With<Collider>, Changed<Transform>)>,
) {
    *step += 1;
    if *step % SANITIZE_EVERY_N_STEPS == 0 {
        for (mut position, mut rotation, mut linear_velocity, mut angular_velocity) in
            &mut bodies
        {
            if !position.0.is_finite() {
                position.0 = Vec3::ZERO;
            } else {
                let clamped = position.0.clamp(
                    Vec3::splat(-MAX_PHYSICS_POSITION),
                    Vec3::splat(MAX_PHYSICS_POSITION),
                );
                if clamped != position.0 {
                    position.0 = clamped;
                }
            }

            if !rotation.0.is_finite() {
                rotation.0 = Quat::IDENTITY;
            }

            if !linear_velocity.0.is_finite() {
                linear_velocity.0 = Vec3::ZERO;
            } else {
                let clamped = linear_velocity.0.clamp(
                    Vec3::splat(-MAX_PHYSICS_VELOCITY),
                    Vec3::splat(MAX_PHYSICS_VELOCITY),
                );
                if clamped != linear_velocity.0 {
                    linear_velocity.0 = clamped;
                }
            }

            if !angular_velocity.0.is_finite() {
                angular_velocity.0 = Vec3::ZERO;
            } else {
                let clamped = angular_velocity.0.clamp(
                    Vec3::splat(-MAX_PHYSICS_VELOCITY),
                    Vec3::splat(MAX_PHYSICS_VELOCITY),
                );
                if clamped != angular_velocity.0 {
                    angular_velocity.0 = clamped;
                }
            }
        }
    }

    for mut transform in &mut colliders {
        if !transform.translation.is_finite() {
            transform.translation = Vec3::ZERO;
        }
        let scale = transform.scale;
        let clamped_scale = if !scale.is_finite() {
            Vec3::ONE
        } else {
            scale.max(Vec3::splat(0.01))
        };
        if clamped_scale != scale {
            transform.scale = clamped_scale;
        }
    }
}

pub(crate) fn setup_physics(
    mut commands: Commands,
    mut time_physics: ResMut<Time<Physics>>,
    mut solver_config: ResMut<SolverConfig>,
    mut state: ResMut<PhysicsSimulationState>,
    server_settings: Option<Res<crate::server::ServerSettings>>,
) {
    if server_settings.is_none() {
        time_physics.pause();
    } else {
        *state = PhysicsSimulationState::Running;
        time_physics.unpause();
        commands.insert_resource(SubstepCount(SERVER_SUBSTEP_COUNT));
        commands.insert_resource(TimeToSleep(SERVER_TIME_TO_SLEEP));
        solver_config.restitution_iterations = SERVER_RESTITUTION_ITERATIONS;
    }
}
