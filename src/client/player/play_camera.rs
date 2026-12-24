use super::{CameraSettings, PlayerCamera};
use crate::client::LocalPlayer;
use crate::common::net::player_life::PlayerLife;
use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions};

const STEP_SMOOTH_MAX: f32 = 0.35;
const STEP_SMOOTH_RATE: f32 = 12.0;
const STEP_SMOOTH_VELOCITY_MAX: f32 = 2.0;
const FOCUS_SNAP_DISTANCE: f32 = 4.0;
const FOCUS_SETTLE_EPSILON: f32 = 0.0015;
const ZOOM_SMOOTH_RATE: f32 = 12.0;
const OCCLUSION_IN_RATE: f32 = 24.0;
const OCCLUSION_OUT_RATE: f32 = 10.0;
const OCCLUSION_SETTLE_EPSILON: f32 = 0.001;
const MAX_DT: f32 = 0.1;
const SHIFT_LOCK_SHOULDER_OFFSET: f32 = 0.49;
const SHIFT_LOCK_OFFSET_RATE: f32 = 12.0;

pub(crate) fn damp_factor(rate: f32, dt: f32) -> f32 {
    if dt <= 0.0 || rate <= 0.0 {
        return 0.0;
    }
    let t = (-rate * dt).exp();
    (1.0 - t).clamp(0.0, 1.0)
}

pub(crate) fn damp_value(current: f32, target: f32, rate: f32, dt: f32) -> f32 {
    let diff = target - current;
    if diff.abs() < f32::EPSILON {
        return target;
    }
    current + diff * damp_factor(rate, dt)
}

pub(crate) fn should_smooth_step(delta_y: f32, grounded: bool, velocity_y: f32) -> bool {
    grounded
        && velocity_y < STEP_SMOOTH_VELOCITY_MAX
        && delta_y > FOCUS_SETTLE_EPSILON
        && delta_y <= STEP_SMOOTH_MAX
}

pub(crate) fn smooth_step_height(
    current_y: f32,
    target_y: f32,
    dt: f32,
    grounded: bool,
    velocity_y: f32,
) -> f32 {
    let delta = target_y - current_y;
    if dt <= 0.0 {
        return current_y;
    }
    if !should_smooth_step(delta, grounded, velocity_y) {
        return target_y;
    }
    damp_value(current_y, target_y, STEP_SMOOTH_RATE, dt)
}

pub(crate) fn smooth_focus(
    current: Vec3,
    target: Vec3,
    dt: f32,
    grounded: bool,
    velocity_y: f32,
) -> Vec3 {
    let delta = target - current;
    if delta.length() > FOCUS_SNAP_DISTANCE {
        return target;
    }
    if dt <= 0.0 {
        return current;
    }
    Vec3::new(
        target.x,
        smooth_step_height(current.y, target.y, dt, grounded, velocity_y),
        target.z,
    )
}

pub(crate) fn smooth_occlusion(current: f32, desired: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return current;
    }
    if (desired - current).abs() < OCCLUSION_SETTLE_EPSILON {
        return desired;
    }
    let rate = if desired < current {
        OCCLUSION_IN_RATE
    } else {
        OCCLUSION_OUT_RATE
    };
    damp_value(current, desired, rate, dt)
}

pub(crate) fn shift_lock_shoulder_target(shift_lock: bool, in_first_person: bool) -> f32 {
    if shift_lock && !in_first_person {
        SHIFT_LOCK_SHOULDER_OFFSET
    } else {
        0.0
    }
}

pub fn update_camera(
    mut mouse_motion: MessageReader<MouseMotion>,
    mut mouse_wheel: MessageReader<MouseWheel>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut player_query: Query<
        (Entity, &mut Transform, Option<&Children>, Option<&PlayerLife>),
        With<LocalPlayer>,
    >,
    mut camera_query: Query<
        (&mut Transform, &mut CameraSettings),
        (With<PlayerCamera>, Without<LocalPlayer>),
    >,
    plan_query: Query<&crate::common::game::movement::PlayerMovementPlan, With<LocalPlayer>>,
    spatial_query: SpatialQuery,
    mut window_query: Query<&mut CursorOptions, With<bevy::window::PrimaryWindow>>,
    time: Res<Time>,
    mut last_log: Local<f32>,
    mut excluded: Local<Vec<Entity>>,
    mut contexts: bevy_egui::EguiContexts,
    menu: Option<Res<crate::client::ui::MainMenuState>>,
    detector: Option<Res<crate::client::detectors::DetectorCursor>>,
) {
    let Some((player_entity, mut player_transform, children, life)) = player_query.iter_mut().next()
    else {
        return;
    };
    let Some((mut camera_transform, mut settings)) = camera_query.iter_mut().next() else {
        return;
    };

    let dt = time.delta_secs().clamp(0.0, MAX_DT);
    let alive = life.is_none_or(PlayerLife::is_alive);

    let mut rotation_move = Vec2::ZERO;
    for event in mouse_motion.read() {
        rotation_move += event.delta;
    }

    let mut scroll_val = 0.0;
    for event in mouse_wheel.read() {
        scroll_val += event.y;
    }
    let pointer_over_ui = contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.egui_wants_pointer_input() || ctx.is_pointer_over_egui());
    if !pointer_over_ui && scroll_val != 0.0 {
        settings.distance = (settings.distance - scroll_val * 0.5).clamp(0.5, 40.0);
    }

    settings.current_distance = damp_value(
        settings.current_distance,
        if alive { settings.distance } else { settings.distance.max(3.0) },
        ZOOM_SMOOTH_RATE,
        dt,
    );

    let in_first_person = alive && settings.current_distance <= 0.6;

    let egui_typing = contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.egui_wants_keyboard_input());
    if keys.any_just_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) && !egui_typing {
        settings.shift_lock = !settings.shift_lock;
    }

    let camera_locked =
        (in_first_person
            || (mouse_buttons.pressed(MouseButton::Right) && !detector.is_some_and(|cursor| cursor.right_pressed))
            || settings.shift_lock)
            && !menu.map_or(false, |menu| menu.visible);
    if let Some(mut cursor_opts) = window_query.iter_mut().next() {
        if camera_locked {
            cursor_opts.visible = false;
            cursor_opts.grab_mode = CursorGrabMode::Locked;
            settings.yaw -= rotation_move.x * 0.005;
            settings.pitch = (settings.pitch - rotation_move.y * 0.005).clamp(-1.4, 1.4);
        } else {
            cursor_opts.visible = true;
            cursor_opts.grab_mode = CursorGrabMode::None;
        }
    }

    if in_first_person {
        player_transform.rotation = Quat::from_rotation_y(settings.yaw);
    }

    let raw_target = player_transform.translation + settings.target_offset;
    let grounded = plan_query
        .iter()
        .next()
        .map(|plan| plan.grounded)
        .unwrap_or(false);
    let velocity_y = plan_query
        .iter()
        .next()
        .map(|plan| plan.velocity.y)
        .unwrap_or(0.0);
    if !settings.focus_initialized {
        settings.focus = raw_target;
        settings.focus_initialized = true;
        settings.occluded_distance = settings.current_distance;
    } else if in_first_person || !grounded {
        settings.focus = raw_target;
    } else {
        settings.focus = smooth_focus(settings.focus, raw_target, dt, grounded, velocity_y);
    }
    let focus = settings.focus;

    let rotation = Quat::from_rotation_y(settings.yaw) * Quat::from_rotation_x(settings.pitch);
    let shoulder_target = shift_lock_shoulder_target(settings.shift_lock, in_first_person);
    let shoulder = damp_value(
        settings.shift_lock_offset,
        shoulder_target,
        SHIFT_LOCK_OFFSET_RATE,
        dt,
    );
    let shoulder = if (shoulder - shoulder_target).abs() < FOCUS_SETTLE_EPSILON {
        shoulder_target
    } else {
        shoulder
    };
    settings.shift_lock_offset = shoulder;
    let shoulder_offset = rotation.mul_vec3(Vec3::new(shoulder, 0.0, 0.0));
    let back_dir = rotation.mul_vec3(Vec3::Z);
    let mut desired_distance = settings.current_distance;

    if !in_first_person {
        if let Ok(dir3) = Dir3::new(back_dir) {
            excluded.clear();
            excluded.push(player_entity);
            if let Some(children) = children {
                excluded.extend(children.iter());
            }
            let filter = SpatialQueryFilter::default()
                .with_excluded_entities(excluded.iter().copied())
                .with_mask(0b0101);
            if let Some(hit) = spatial_query.cast_ray(
                focus + shoulder_offset,
                dir3,
                settings.current_distance,
                true,
                &filter,
            ) {
                desired_distance = (hit.distance - 0.15).max(0.2);
            }
        }
    } else {
        desired_distance = 0.0;
    }

    let final_distance = if in_first_person {
        settings.occluded_distance = 0.0;
        0.0
    } else {
        if !settings.focus_initialized {
            settings.occluded_distance = desired_distance;
            desired_distance
        } else {
            let smoothed = smooth_occlusion(settings.occluded_distance, desired_distance, dt);
            settings.occluded_distance = smoothed.clamp(0.2, settings.current_distance.max(0.2));
            settings.occluded_distance
        }
    };

    let final_offset = shoulder_offset + rotation.mul_vec3(Vec3::new(0.0, 0.0, final_distance));
    camera_transform.translation = focus + final_offset;
    camera_transform.rotation = rotation;

    let now = time.elapsed_secs();
    if now - *last_log >= 1.0 {
        *last_log = now;
        debug!(
            "PLAYER_LOG: update_camera current_distance={}, final_distance={}, camera_translation={:?}, target_translation={:?}",
            settings.current_distance,
            final_distance,
            camera_transform.translation,
            focus
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damp_factor_is_zero_without_time() {
        assert_eq!(damp_factor(10.0, 0.0), 0.0);
    }

    #[test]
    fn damp_factor_grows_with_rate() {
        let slow = damp_factor(2.0, 1.0 / 60.0);
        let fast = damp_factor(20.0, 1.0 / 60.0);
        assert!(slow > 0.0);
        assert!(fast > slow);
        assert!(fast < 1.0);
    }

    #[test]
    fn damp_value_never_overshoots() {
        let up = damp_value(0.0, 1.0, 8.0, 1.0 / 60.0);
        assert!(up > 0.0);
        assert!(up < 1.0);
        let down = damp_value(1.0, 0.0, 8.0, 1.0 / 60.0);
        assert!(down > 0.0);
        assert!(down < 1.0);
    }

    #[test]
    fn step_up_is_smoothed_not_instant() {
        let current = Vec3::new(0.0, 0.7, 0.0);
        let stepped = Vec3::new(0.0, 0.98, 0.0);
        let once = smooth_focus(current, stepped, 1.0 / 60.0, true, 0.0);
        assert!(once.y > current.y);
        assert!(once.y < stepped.y);
        let rise = once.y - current.y;
        assert!(rise < 0.1);
        assert!(rise > 0.005);
    }

    #[test]
    fn focus_settles_after_step_up() {
        let mut focus = Vec3::new(0.0, 0.7, 0.0);
        let target = Vec3::new(0.0, 0.98, 0.0);
        for _ in 0..120 {
            focus = smooth_focus(focus, target, 1.0 / 60.0, true, 0.0);
        }
        assert!((focus.y - target.y).abs() < 0.005);
        assert_eq!(focus.x, target.x);
    }

    #[test]
    fn horizontal_follow_is_instant() {
        let current = Vec3::ZERO;
        let target = Vec3::new(1.0, 0.0, 0.0);
        let once = smooth_focus(current, target, 1.0 / 60.0, true, 0.0);
        assert_eq!(once.x, target.x);
        assert_eq!(once.z, target.z);
    }

    #[test]
    fn large_vertical_jump_snaps() {
        let current = Vec3::new(0.0, 1.0, 0.0);
        let jumped = Vec3::new(0.0, 2.5, 0.0);
        assert_eq!(smooth_focus(current, jumped, 1.0 / 60.0, true, 0.0), jumped);
    }

    #[test]
    fn large_fall_snaps() {
        let current = Vec3::new(0.0, 5.0, 0.0);
        let fallen = Vec3::new(0.0, 1.0, 0.0);
        assert_eq!(smooth_focus(current, fallen, 1.0 / 60.0, true, 0.0), fallen);
    }

    #[test]
    fn step_down_snaps_without_lag() {
        let current = Vec3::new(0.0, 1.0, 0.0);
        let stepped = Vec3::new(0.0, 0.72, 0.0);
        assert_eq!(smooth_focus(current, stepped, 1.0 / 60.0, true, 0.0), stepped);
    }

    #[test]
    fn jump_ascent_has_no_lag_while_airborne() {
        let current = Vec3::new(0.0, 1.0, 0.0);
        let risen = Vec3::new(0.0, 1.2, 0.0);
        assert_eq!(smooth_focus(current, risen, 1.0 / 60.0, false, 5.0), risen);
    }

    #[test]
    fn jump_takeoff_has_no_lag_with_upward_velocity() {
        let current = Vec3::new(0.0, 0.7, 0.0);
        let risen = Vec3::new(0.0, 0.9, 0.0);
        assert_eq!(smooth_focus(current, risen, 1.0 / 60.0, true, 14.0), risen);
        assert!(should_smooth_step(0.2, true, 14.0) == false);
        assert!(should_smooth_step(0.28, true, 0.0) == true);
        assert!(should_smooth_step(-0.28, true, 0.0) == false);
        assert!(should_smooth_step(0.28, false, 0.0) == false);
    }

    #[test]
    fn teleport_snaps_focus() {
        let current = Vec3::ZERO;
        let far = Vec3::new(50.0, 10.0, -30.0);
        assert_eq!(smooth_focus(current, far, 1.0 / 60.0, true, 0.0), far);
    }

    #[test]
    fn occlusion_zooms_in_faster_than_out() {
        let start = 4.5;
        let pulled_in = smooth_occlusion(start, 1.0, 1.0 / 60.0);
        let pushed_out = smooth_occlusion(1.0, start, 1.0 / 60.0);
        let in_step = (start - pulled_in).abs();
        let out_step = (pushed_out - 1.0).abs();
        assert!(in_step > out_step);
    }

    #[test]
    fn occlusion_never_overshoots() {
        let value = smooth_occlusion(4.5, 1.0, 1.0 / 60.0);
        assert!(value < 4.5);
        assert!(value > 1.0);
        let value = smooth_occlusion(1.0, 4.5, 1.0 / 60.0);
        assert!(value > 1.0);
        assert!(value < 4.5);
    }

    #[test]
    fn shoulder_target_only_applies_when_locked_in_third_person() {
        assert_eq!(
            shift_lock_shoulder_target(true, false),
            SHIFT_LOCK_SHOULDER_OFFSET
        );
        assert_eq!(shift_lock_shoulder_target(true, true), 0.0);
        assert_eq!(shift_lock_shoulder_target(false, false), 0.0);
        assert_eq!(shift_lock_shoulder_target(false, true), 0.0);
    }
}
