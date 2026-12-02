use avian3d::prelude::{
    AngularVelocity, Collider, CollidingEntities, ComputedMass, LinearVelocity, MoveAndSlide,
    MoveAndSlideConfig, MoveAndSlideHitData, MoveAndSlideHitResponse, RigidBody, SimpleCollider,
    SpatialQueryFilter,
};
use bevy::ecs::query::QueryFilter;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect, serde::Serialize, serde::Deserialize)]
pub enum SpeedResponse {
    #[default]
    Linear,
    Exponential,
}

#[derive(Clone, Copy, Debug, PartialEq, Resource)]
pub struct CharacterMoveState {
    pub horizontal_velocity: Vec2,
    pub jump_buffered_at: Option<f32>,
    pub prev_jump_held: bool,
    pub ground_contact_steps: u32,
    pub grounded_until: Option<f32>,
    pub support: Option<Entity>,
    pub support_velocity: Vec2,
}

impl Default for CharacterMoveState {
    fn default() -> Self {
        Self {
            horizontal_velocity: Vec2::ZERO,
            jump_buffered_at: None,
            prev_jump_held: false,
            ground_contact_steps: 0,
            grounded_until: None,
            support: None,
            support_velocity: Vec2::ZERO,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CharacterMoveParams {
    pub wish_direction: Vec2,
    pub jump_held: bool,
    pub speed: f32,
    pub jump_power: f32,
    pub gravity: f32,
    pub speed_response: SpeedResponse,
    pub dt: f32,
    pub elapsed: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct CharacterMoveOutput {
    pub velocity: Vec3,
    pub position_y: Option<f32>,
    pub position_xz: Option<Vec2>,
    pub grounded: bool,
}

#[derive(Component, Clone, Copy, Debug, Default)]
pub struct PlayerMovementPlan {
    pub velocity: Vec3,
    pub position_y: Option<f32>,
    pub position_xz: Option<Vec2>,
    pub rotation: Option<Quat>,
    pub grounded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveValidationConfig {
    pub hard_speed_limit: f32,
    pub max_fall_speed: f32,
    pub jump_power: f32,
    pub gravity_mag: f32,
}

impl MoveValidationConfig {
    pub fn new(
        hard_speed_limit: f32,
        max_fall_speed: f32,
        jump_power: f32,
        gravity_mag: f32,
    ) -> Self {
        Self {
            hard_speed_limit,
            max_fall_speed,
            jump_power,
            gravity_mag,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClientMoveClaim {
    pub position: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    pub yaw: f32,
    pub in_first_person: bool,
    pub in_shift_lock: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValidatedMove {
    pub position: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    pub yaw: f32,
    pub in_first_person: bool,
    pub in_shift_lock: bool,
    pub accepted: bool,
}
