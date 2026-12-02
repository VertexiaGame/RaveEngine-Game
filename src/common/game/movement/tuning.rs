use bevy::prelude::*;

pub const DEFAULT_WALK_SPEED: f32 = 16.0 * 0.28;

pub const DEFAULT_PLAYER_GRAVITY: f32 = 186.9 * 0.28;

pub const GROUND_ACCEL: f32 = 60.0;

pub const GROUND_DECEL: f32 = 60.0;

pub const AIR_ACCEL: f32 = 30.0;

pub const AIR_DECEL: f32 = 45.0;

pub const EXP_GROUND_RESPONSE: f32 = 12.0;

pub const EXP_AIR_RESPONSE: f32 = 5.0;

pub const HARD_SPEED_LIMIT: f32 = 40.0;

pub const MAX_FALL_SPEED: f32 = 14.0;

pub const TURN_SPEED: f32 = 25.0;

pub const JUMP_BUFFER_SECS: f32 = 0.15;

pub const HELD_JUMP_REPEAT_GROUND_STEPS: u32 = 3;

pub const PLAYER_HALF_WIDTH: f32 = 1.0 * 0.28;

pub const PLAYER_HALF_HEIGHT: f32 = 2.5 * 0.28;

pub const PLAYER_HALF_DEPTH: f32 = 0.585 * 0.28;

pub const MAX_STEP_HEIGHT: f32 = 0.29;

pub const MIN_STEP_HEIGHT: f32 = 0.05;

pub const MAX_SLOPE_COS: f32 = 0.7071;

pub const GROUNDED_GRACE_SECS: f32 = 0.05;

pub const PUSH_FACING_MIN_DOT: f32 = 0.4;

pub const PUSH_FORCE: f32 = 260.0;

pub const MAX_PUSH_ACCEL: f32 = 110.0;

pub const PUSH_ANGULAR_GAIN: f32 = 3.0;

pub const PUSH_MAX_ANGULAR_SPEED: f32 = 5.0;

pub const VALIDATION_SUPPORT_ALLOWANCE: f32 = 8.0;

pub const VALIDATION_RISE_ALLOWANCE: f32 = 12.0;

pub const VALIDATION_HORIZ_GRACE: f32 = 0.7;

pub const VALIDATION_VERT_GRACE: f32 = 0.35;

pub const VALIDATION_BUDGET_SLACK: f32 = 2.5;

pub const VALIDATION_BUDGET_MAX: f32 = 4.0;

pub const VALIDATION_MAX_DT: f32 = 1.0;

pub const VALIDATION_VELOCITY_TOLERANCE: f32 = 1.5;

pub const VALIDATION_VIOLATION_LOG_THRESHOLD: u32 = 40;
