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
    if snap_config.enabled && snap_config.rotation_angle > 0.0 {
        drag_state.accumulated_rotation += raw_delta;
        let snapped_total = apply_snap_angle(drag_state.accumulated_rotation, snap_config);
        let applied_delta = snapped_total - drag_state.applied_rotation;
        drag_state.applied_rotation = snapped_total;
        applied_delta
    } else {
        raw_delta
    }
}
