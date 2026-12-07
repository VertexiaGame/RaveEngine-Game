use super::components::*;
use super::mode::*;
use super::state::*;
use crate::common::game::bricks::components::{Brick, BrickShapeComponent, BrickStuds};
use crate::common::game::bricks::studs;
use crate::common::game::bricks::studs::{StudsAssets, StudsExtension};
use crate::common::game::physics::PhysicsSimulationState;
use crate::common::net::components::NetworkTransform;
use crate::common::net::player_life::PlayerLife;
use avian3d::prelude::*;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::Ref;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use lightyear::prelude::*;

pub(crate) fn interpolate_local_player_transform(
    fixed_time: Res<Time<Fixed>>,
    mut query: Query<(&mut Transform, &LocalInterpState), (With<LocalPlayer>, Without<Replicate>)>,
) {
    let alpha = fixed_time.overstep_fraction().clamp(0.0, 1.0);
    for (mut transform, interp) in &mut query {
        if !interp.initialized {
            continue;
        }
        transform.translation = interp.prev.translation.lerp(interp.curr.translation, alpha);
        transform.rotation = interp.prev.rotation.slerp(interp.curr.rotation, alpha);
    }
}

pub(crate) fn snap_to_server(
    server_position: Vec3,
    output: &mut crate::common::game::movement::CharacterMoveOutput,
) {
    output.position_xz = Some(Vec2::new(server_position.x, server_position.z));
    output.position_y = Some(server_position.y);
}

pub(crate) fn should_snap_to_server(
    sample: Option<&ServerSample>,
    current: Vec3,
    now: f64,
    threshold: f32,
    max_age: f64,
    rtt: std::time::Duration,
    current_speed: f32,
) -> bool {
    let Some(sample) = sample else {
        return false;
    };
    if now - sample.received_at > max_age {
        return false;
    }
    let lag = (now - sample.received_at) as f32 + rtt.as_secs_f32();
    let expected = sample.translation + sample.velocity * lag;
    let effective_threshold = threshold + current_speed.max(0.0) * SNAP_SPEED_MARGIN_SECS;
    (expected - current).length() > effective_threshold
}

pub(crate) fn apply_local_player_teleport(
    mut prediction: ResMut<LocalPredictionState>,
    mut players: Query<
        (
            &NetworkTransform,
            &mut Position,
            &mut LinearVelocity,
            &mut Transform,
            &mut LocalInterpState,
            &mut crate::common::game::movement::PlayerMovementPlan,
        ),
        (With<LocalPlayer>, Without<Replicate>),
    >,
) {
    for (network, mut position, mut velocity, mut transform, mut interp, mut plan) in &mut players {
        if interp.teleport_epoch == network.teleport_epoch {
            continue;
        }

        position.0 = network.translation;
        velocity.0 = Vec3::ZERO;
        transform.translation = network.translation;
        *plan = Default::default();
        *prediction = LocalPredictionState::default();

        // reset interpolation so the player snaps to the destination
        interp.prev = *transform;
        interp.curr = *transform;
        interp.initialized = true;
        interp.teleport_epoch = network.teleport_epoch;
    }
}

pub(crate) fn predict_local_player_transform(
    mut prediction: ResMut<LocalPredictionState>,
    keys: Res<ButtonInput<KeyCode>>,
    mut contexts: EguiContexts,
    camera_query: Query<&crate::client::player::CameraSettings, With<crate::client::player::PlayerCamera>>,
    mut local_query: Query<
        (
            Entity,
            &crate::common::net::components::Player,
            &Collider,
            Ref<NetworkTransform>,
            &Position,
            &Rotation,
            &LinearVelocity,
            &mut crate::common::game::movement::PlayerMovementPlan,
            Option<&PlayerLife>,
        ),
        (With<LocalPlayer>, Without<Replicate>),
    >,
    support_velocities: Query<&LinearVelocity, Without<LocalPlayer>>,
    move_and_slide: MoveAndSlide,
    time: Res<Time>,
    stats: Res<ReplicationStats>,
    mut sim_clock: Local<f64>,
) {
    use crate::common::game::movement::*;

    let Some((
        player_entity,
        player,
        collider,
        net_transform,
        position,
        rotation,
        lin_vel,
        mut plan,
        life,
    )) = local_query.iter_mut().next()
    else {
        return;
    };
    if life.is_some_and(|life| !life.is_alive()) {
        return;
    }
    let Some(camera_settings) = camera_query.iter().next() else {
        return;
    };

    let wants_keyboard = if let Ok(ctx) = contexts.ctx_mut() {
        ctx.egui_wants_keyboard_input()
    } else {
        false
    };

    let dt = time.delta_secs().min(0.1);
    *sim_clock += dt as f64;
    let elapsed = time.elapsed_secs();

    let w = !wants_keyboard && keys.pressed(KeyCode::KeyW);
    let a = !wants_keyboard && keys.pressed(KeyCode::KeyA);
    let s = !wants_keyboard && keys.pressed(KeyCode::KeyS);
    let d = !wants_keyboard && keys.pressed(KeyCode::KeyD);
    let jump_held = !wants_keyboard && keys.pressed(KeyCode::Space);

    let rotation_y = Quat::from_rotation_y(camera_settings.yaw);
    let forward = rotation_y * Vec3::NEG_Z;
    let right = rotation_y * Vec3::X;

    let mut move_direction = Vec3::ZERO;
    if w {
        move_direction += forward;
    }
    if s {
        move_direction -= forward;
    }
    if a {
        move_direction -= right;
    }
    if d {
        move_direction += right;
    }

    let direction = if move_direction.length_squared() > 0.001 {
        move_direction.normalize()
    } else {
        Vec3::ZERO
    };
    let has_input = direction != Vec3::ZERO;

    let support_velocity = prediction
        .movement
        .support
        .and_then(|support| support_velocities.get(support).ok())
        .map(|velocity| velocity.0);

    let filter = SpatialQueryFilter::default()
        .with_excluded_entities([player_entity])
        .with_mask(0b0011);

    let params = CharacterMoveParams {
        wish_direction: Vec2::new(direction.x, direction.z),
        jump_held,
        speed: player.speed,
        jump_power: player.jump_power,
        gravity: player.gravity,
        speed_response: player.speed_response,
        dt,
        elapsed,
    };
    let yaw = rotation.0.to_euler(EulerRot::YXZ).0;
    let mut output = character_move(
        position.0,
        lin_vel.0,
        yaw,
        &mut prediction.movement,
        &params,
        collider,
        &move_and_slide,
        &filter,
        support_velocity,
    );

    let mut predicted_pos = position.0;
    if let Some(y) = output.position_y {
        predicted_pos.y = y;
    }
    if let Some(xz) = output.position_xz {
        predicted_pos.x = xz.x;
        predicted_pos.z = xz.y;
    }

    if net_transform.is_changed() {
        prediction.server_sample = Some(ServerSample {
            received_at: *sim_clock,
            translation: net_transform.translation,
            velocity: net_transform.velocity,
        });
    }

    let mut final_pos = predicted_pos;
    if let Some(y) = output.position_y {
        final_pos.y = y;
    }
    if let Some(xz) = output.position_xz {
        final_pos.x = xz.x;
        final_pos.z = xz.y;
    }

    if should_snap_to_server(
        prediction.server_sample.as_ref(),
        final_pos,
        *sim_clock,
        LOCAL_SNAP_THRESHOLD,
        LOCAL_SERVER_SAMPLE_MAX_AGE,
        stats.rtt,
        output.velocity.length(),
    ) {
        snap_to_server(
            prediction.server_sample.as_ref().unwrap().translation,
            &mut output,
        );
    }

    let in_first_person = camera_settings.current_distance <= 0.6;
    let rotation_out = if in_first_person || camera_settings.shift_lock {
        let target_rotation = Quat::from_rotation_y(camera_settings.yaw + std::f32::consts::PI);
        if in_first_person {
            Some(target_rotation)
        } else {
            let turn_factor = 1.0 - (-TURN_SPEED * dt).exp();
            Some(rotation.0.slerp(target_rotation, turn_factor))
        }
    } else if has_input {
        let target_angle = direction.z.atan2(direction.x);
        let target_rotation = Quat::from_rotation_y(-target_angle + std::f32::consts::FRAC_PI_2);
        let turn_factor = 1.0 - (-TURN_SPEED * dt).exp();
        Some(rotation.0.slerp(target_rotation, turn_factor))
    } else {
        None
    };

    plan.velocity = output.velocity;
    plan.position_y = output.position_y;
    plan.position_xz = output.position_xz;
    plan.rotation = rotation_out;
    plan.grounded = output.grounded;
}

pub(crate) fn apply_local_player_movement(
    mut local_query: Query<
        (
            &mut Position,
            &mut Rotation,
            &mut LinearVelocity,
            &mut Transform,
            &crate::common::game::movement::PlayerMovementPlan,
            &CollidingEntities,
            &mut LocalInterpState,
            Option<&PlayerLife>,
        ),
        (With<LocalPlayer>, Without<Replicate>),
    >,
    mut dynamic_bodies: Query<
        (
            Entity,
            &Transform,
            &RigidBody,
            &mut LinearVelocity,
            &mut AngularVelocity,
            &ComputedMass,
            &Collider,
        ),
        Without<crate::common::game::movement::PlayerMovementPlan>,
    >,
    time: Res<Time<Physics>>,
) {
    for (mut position, mut rotation, mut lin_vel, mut transform, plan, colliding, mut interp, life) in
        &mut local_query
    {
        if life.is_some_and(|life| !life.is_alive()) {
            continue;
        }
        lin_vel.0 = plan.velocity;
        if let Some(xz) = plan.position_xz {
            position.0.x = xz.x;
            position.0.z = xz.y;
        }
        if let Some(y) = plan.position_y {
            position.0.y = y;
        }
        if let Some(target_rotation) = plan.rotation {
            transform.rotation = target_rotation;
            rotation.0 = target_rotation;
        }
        crate::common::game::movement::push_collided_dynamic_bodies(
            position.0,
            Vec2::new(plan.velocity.x, plan.velocity.z),
            colliding,
            &mut dynamic_bodies,
            time.delta_secs(),
        );
        interp.prev = interp.curr;
        interp.curr = Transform {
            translation: position.0,
            rotation: plan.rotation.unwrap_or(rotation.0),
            scale: transform.scale,
        };
        interp.initialized = true;
    }
}

pub(crate) fn index_confirmed_transforms<'a, T>(
    index: &mut std::collections::HashMap<u64, Transform>,
    transforms: impl Iterator<Item = (&'a crate::common::net::components::Player, T)>,
) where
    T: std::ops::Deref<Target = Transform>,
{
    index.clear();
    for (player, transform) in transforms {
        index.entry(player.client_id).or_insert(*transform);
    }
}

pub(crate) fn sync_predicted_interpolated_transforms(
    mut predicted_interpolated_query: Query<
        (&crate::common::net::components::Player, &mut Transform),
        (
            Or<(With<Predicted>, With<Interpolated>)>,
            Without<LocalPlayer>,
        ),
    >,
    confirmed_query: Query<
        (&crate::common::net::components::Player, Ref<Transform>),
        (
            Without<Predicted>,
            Without<Interpolated>,
            Without<Replicate>,
        ),
    >,
    mut confirmed_transforms: Local<std::collections::HashMap<u64, Transform>>,
    mut last_confirmed_count: Local<usize>,
) {
    let mut changed = false;
    let mut count = 0;
    for (_player, transform) in &confirmed_query {
        count += 1;
        changed |= transform.is_changed();
    }
    if changed || count != *last_confirmed_count {
        *last_confirmed_count = count;
        index_confirmed_transforms(&mut confirmed_transforms, confirmed_query.iter());
    }
    for (player, mut transform) in &mut predicted_interpolated_query {
        if let Some(confirmed) = confirmed_transforms.get(&player.client_id) {
            if *transform != *confirmed {
                *transform = *confirmed;
            }
        }
    }
}
