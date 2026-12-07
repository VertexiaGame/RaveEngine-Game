use bevy::prelude::*;

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhysicsSimulationState {
    #[default]
    Stopped,
    Running,
}

#[derive(Message, Clone, Copy, Debug)]
pub enum PhysicsSimulationAction {
    Play,
    Stop,
    Replay,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct TransformBackup(pub Transform);

#[derive(Component, Clone, Copy, Debug)]
pub struct PhysicsAttached;

#[derive(Component)]
pub(crate) struct SurfaceVelocity(pub Vec3);

pub(crate) const BRICK_LINEAR_DAMPING: f32 = 0.04;
pub(crate) const BRICK_ANGULAR_DAMPING: f32 = 0.05;

pub(crate) const MAX_PHYSICS_POSITION: f32 = 100_000.0;
pub(crate) const MAX_PHYSICS_VELOCITY: f32 = 5_000.0;

pub const SERVER_SUBSTEP_COUNT: u32 = 4;
pub const SERVER_TIME_TO_SLEEP: f32 = 0.3;
pub const SERVER_RESTITUTION_ITERATIONS: usize = 1;

pub(crate) const SANITIZE_EVERY_N_STEPS: u32 = 10;
