use super::state::*;
use super::tuning::*;
use avian3d::prelude::{
    AngularVelocity, Collider, CollidingEntities, ComputedMass, LinearVelocity, MoveAndSlide,
    MoveAndSlideConfig, MoveAndSlideHitData, MoveAndSlideHitResponse, RigidBody, SimpleCollider,
    SpatialQueryFilter,
};
use bevy::ecs::query::QueryFilter;
use bevy::prelude::*;

pub fn apply_gravity(velocity: Vec3, gravity: f32, dt: f32) -> Vec3 {
    let mut velocity = velocity;
    velocity.y -= gravity * dt;
    if velocity.y < -MAX_FALL_SPEED {
        velocity.y = -MAX_FALL_SPEED;
    }
    velocity
}

pub fn horizontal_acceleration(
    horizontal: Vec2,
    grounded: bool,
    wish: Vec2,
    speed: f32,
    dt: f32,
    response: SpeedResponse,
) -> Vec2 {
    let has_wish = wish.length_squared() > 0.001;
    let target = if has_wish { wish * speed } else { Vec2::ZERO };
    let mut horizontal = match response {
        SpeedResponse::Linear if grounded => target,
        SpeedResponse::Linear => {
            let rate = if has_wish { AIR_ACCEL } else { AIR_DECEL };
            horizontal.move_towards(target, rate * dt)
        }
        SpeedResponse::Exponential => {
            let rate = if grounded {
                EXP_GROUND_RESPONSE
            } else {
                EXP_AIR_RESPONSE
            };
            let t = 1.0 - (-rate * dt).exp();
            horizontal.lerp(target, t)
        }
    };
    let limit = speed.max(HARD_SPEED_LIMIT);
    if horizontal.length() > limit {
        horizontal = horizontal.normalize() * limit;
    }
    horizontal
}

pub fn update_jump(
    state: &mut CharacterMoveState,
    on_ground: bool,
    jump_held: bool,
    elapsed: f32,
) -> bool {
    let just_pressed = jump_held && !state.prev_jump_held;
    state.prev_jump_held = jump_held;
    if just_pressed {
        state.jump_buffered_at = Some(elapsed);
    }
    if state
        .jump_buffered_at
        .is_some_and(|buffered| elapsed - buffered > JUMP_BUFFER_SECS)
    {
        state.jump_buffered_at = None;
    }
    if on_ground {
        state.last_grounded_at = Some(elapsed);
    }
    let can_jump = state
        .last_grounded_at
        .is_some_and(|last_contact| elapsed - last_contact <= COYOTE_TIME_SECS);
    if can_jump && (state.jump_buffered_at.is_some() || (on_ground && jump_held)) {
        state.jump_buffered_at = None;
        state.last_grounded_at = None;
        return true;
    }
    false
}

pub fn character_move(
    center: Vec3,
    current_velocity: Vec3,
    yaw: f32,
    state: &mut CharacterMoveState,
    params: &CharacterMoveParams,
    collider: &Collider,
    move_and_slide: &MoveAndSlide,
    filter: &SpatialQueryFilter,
    support_velocity: Option<Vec3>,
) -> CharacterMoveOutput {
    let rotation = Quat::from_rotation_y(yaw);
    let has_wish = params.wish_direction.length_squared() > 0.001;
    let dt = params.dt.max(0.0);
    let dt_duration = std::time::Duration::from_secs_f32(dt);
    let elapsed = params.elapsed;

    let mut velocity = apply_gravity(current_velocity, params.gravity, dt);

    let grounded_before = state
        .last_grounded_at
        .is_some_and(|last_contact| elapsed - last_contact <= GROUNDED_GRACE_SECS);
    let jump_enabled = params.jump_power > 0.0;
    if !jump_enabled {
        state.jump_buffered_at = None;
    }
    let jump_held = params.jump_held && jump_enabled;
    let jumped = update_jump(state, false, jump_held, elapsed);
    if jumped {
        velocity = apply_gravity(Vec3::Y * params.jump_power, params.gravity, dt);
    }

    state.horizontal_velocity = horizontal_acceleration(
        state.horizontal_velocity,
        grounded_before,
        params.wish_direction,
        params.speed,
        dt,
        params.speed_response,
    );
    let mut horizontal = state.horizontal_velocity;

    if grounded_before {
        horizontal += support_velocity.unwrap_or_default().xz();
    }
    let limit = params.speed.max(HARD_SPEED_LIMIT);
    if horizontal.length() > limit {
        horizontal = horizontal.normalize() * limit;
    }
    velocity.x = horizontal.x;
    velocity.z = horizontal.y;

    let (position, projected, support_hit) = {
        let config = MoveAndSlideConfig {
            skin_width: 0.02,
            ..default()
        };
        let slide = |slide_velocity: Vec3, slide_position: Vec3| {
            let mut support_hit = None;
            let mut wall_hit = false;
            let out = move_and_slide.move_and_slide(
                collider,
                slide_position,
                rotation,
                slide_velocity,
                dt_duration,
                &config,
                filter,
                |hit: MoveAndSlideHitData| {
                    let normal = hit.normal.as_vec3();
                    if normal.y >= MAX_SLOPE_COS {
                        support_hit = Some(hit.entity);
                    } else {
                        wall_hit = true;
                    }
                    MoveAndSlideHitResponse::Accept
                },
            );
            (out.position, out.projected_velocity, support_hit, wall_hit)
        };

        let (slide_position, slide_velocity, support_hit, wall_hit) = slide(velocity, center);
        let input_horizontal = horizontal.length();
        let blocked =
            input_horizontal > 0.0001 && slide_velocity.xz().length() < input_horizontal * 0.7;

        if has_wish && dt > 0.0 && grounded_before && !jumped && (blocked || wall_hit) {
            let (up_position, _, _, _) = slide(Vec3::Y * (MAX_STEP_HEIGHT / dt), slide_position);
            let forward_velocity = Vec3::new(horizontal.x, 0.0, horizontal.y);
            let (fwd_position, _, _, _) = slide(forward_velocity, up_position);
            let (down_position, down_velocity, step_support, _) =
                slide(Vec3::NEG_Y * ((MAX_STEP_HEIGHT + 0.15) / dt), fwd_position);
            let rise = down_position.y - slide_position.y;
            if rise >= MIN_STEP_HEIGHT && step_support.is_some() {
                (down_position, down_velocity, step_support)
            } else {
                (slide_position, slide_velocity, support_hit)
            }
        } else {
            (slide_position, slide_velocity, support_hit)
        }
    };

    let on_ground = !jumped && (grounded_before || velocity.y <= 0.0) && support_hit.is_some();
    let landing_jump = on_ground && update_jump(state, true, jump_held, elapsed);
    let grounded =
        !jumped && !landing_jump && (on_ground || (grounded_before && projected.y <= 0.5));
    if on_ground && !landing_jump {
        state.support = support_hit;
    } else if !grounded {
        state.support = None;
    }

    let mut output_velocity = Vec3::new(velocity.x, projected.y, velocity.z);
    if landing_jump {
        output_velocity.y = params.jump_power;
    }

    CharacterMoveOutput {
        velocity: output_velocity,
        position_y: Some(position.y),
        position_xz: Some(Vec2::new(position.x, position.z)),
        grounded,
        jumped: jumped || landing_jump,
    }
}
