use crate::studio::tools::state::*;
pub(crate) fn apply_snap(value: f32, snap_config: &SnapConfig) -> f32 {
    if snap_config.enabled && snap_config.distance > 0.0 {
        let snap_interval = snap_config.distance * 0.28;
        (value / snap_interval).round() * snap_interval
    } else {
        value
    }
}
pub(crate) fn apply_snap_angle(angle_radians: f32, snap_config: &SnapConfig) -> f32 {
    if snap_config.enabled && snap_config.rotation_angle > 0.0 {
        let snap_interval = snap_config.rotation_angle.to_radians();
        (angle_radians / snap_interval).round() * snap_interval
    } else {
        angle_radians
    }
}
pub(crate) fn accumulate_snapped_rotation(
    drag_state: &mut DragState,
    raw_delta: f32,
    snap_config: &SnapConfig,
) -> f32 {
    drag_state.accumulated_rotation += raw_delta;
    let snapped_total = apply_snap_angle(drag_state.accumulated_rotation, snap_config);
    let applied_delta = snapped_total - drag_state.applied_rotation;
    drag_state.applied_rotation = snapped_total;
    applied_delta
}

#[cfg(test)]
#[test]
fn rotation_tracks_the_total_angle_across_snap_steps() {
    let mut state = DragState::default();
    let mut config = SnapConfig { rotation_angle: 45.0, ..Default::default() };
    let step = config.rotation_angle.to_radians();

    assert_eq!(accumulate_snapped_rotation(&mut state, step * 0.4, &config), 0.0);
    assert_eq!(accumulate_snapped_rotation(&mut state, step * 0.4, &config), step);
    assert_eq!(state.applied_rotation, step);
    assert_eq!(accumulate_snapped_rotation(&mut state, -step * 0.8, &config), -step);
    assert_eq!(state.applied_rotation, 0.0);

    config.enabled = false;
    accumulate_snapped_rotation(&mut state, step * 0.3, &config);
    accumulate_snapped_rotation(&mut state, step * 0.3, &config);
    assert!((state.applied_rotation - step * 0.6).abs() < 1e-6);
}
