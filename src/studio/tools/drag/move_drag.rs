use bevy::prelude::*;
use crate::common::game::bricks::components::Brick;
use crate::studio::gizmos::ToolGizmo;
use crate::studio::tools::history::*;
use crate::studio::tools::state::*;
use super::math::*;
use super::snap::*;
pub fn handle_drag_start(
    mut drags: MessageReader<Pointer<DragStart>>,
    gizmos: Query<&ToolGizmo>,
    mut drag_state: ResMut<DragState>,
    bricks: Query<
        (
            &Transform,
            &GlobalTransform,
            Option<&ChildOf>,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
            Option<&crate::common::game::assets::components::Image>,
            Option<&crate::common::game::assets::components::Mesh>,
            Option<&crate::common::game::assets::components::Sound>,
        ),
        Or<(
            With<Brick>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
        )>,
    >,
    parent_global_query: Query<&GlobalTransform>,
    selection: Res<Selection>,
) {
    for drag in drags.read() {
        if drag.button != PointerButton::Primary {
            continue;
        }
        let target = drag.event_target();
        if let Ok(gizmo) = gizmos.get(target) {
            drag_state.active = true;
            drag_state.gizmo_entity = Some(target);
            drag_state.start_translation = None;
            drag_state.start_scale = None;
            drag_state.start_cursor = None;
            drag_state.start_rotation_angle = None;
            drag_state.accumulated_displacement = 0.0;
            drag_state.accumulated_rotation = 0.0;
            drag_state.applied_rotation = 0.0;
            drag_state.start_entities =
                capture_drag_starts(&selection, gizmo.target, &bricks, &parent_global_query);
        }
    }
}
pub fn handle_drag(
    mut drags: MessageReader<Pointer<Drag>>,
    gizmos: Query<&ToolGizmo>,
    mut bricks: Query<
        (
            &mut Transform,
            &GlobalTransform,
            Option<&ChildOf>,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
            Option<&crate::common::game::assets::components::Image>,
            Option<&crate::common::game::assets::components::Mesh>,
            Option<&crate::common::game::assets::components::Sound>,
        ),
        Or<(
            With<Brick>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
        )>,
    >,
    mut drag_state: ResMut<DragState>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    snap_config: Res<SnapConfig>,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    if *physics_state == crate::common::game::physics::PhysicsSimulationState::Running {
        drag_state.active = false;
        drag_state.start_entities.clear();
        return;
    }
    if !drag_state.active {
        return;
    }
    let Some(gizmo_entity) = drag_state.gizmo_entity else {
        return;
    };
    let Ok(gizmo) = gizmos.get(gizmo_entity) else {
        drag_state.active = false;
        drag_state.gizmo_entity = None;
        drag_state.start_translation = None;
        drag_state.start_scale = None;
        drag_state.start_cursor = None;
        drag_state.start_rotation_angle = None;
        drag_state.start_entities.clear();
        drag_state.accumulated_displacement = 0.0;
        drag_state.accumulated_rotation = 0.0;
        drag_state.applied_rotation = 0.0;
        return;
    };
    let Ok((_brick_transform, brick_global, _, _, _, _, _)) = bricks.get(gizmo.target) else {
        drag_state.active = false;
        drag_state.gizmo_entity = None;
        drag_state.start_translation = None;
        drag_state.start_scale = None;
        drag_state.start_cursor = None;
        drag_state.start_rotation_angle = None;
        drag_state.start_entities.clear();
        drag_state.accumulated_displacement = 0.0;
        drag_state.accumulated_rotation = 0.0;
        drag_state.applied_rotation = 0.0;
        return;
    };
    let Some((camera, camera_transform)) = camera_query.iter().next() else {
        return;
    };
    let Ok(window) = windows.single() else { return };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };
    let center_world = group_center(&drag_state.start_entities);
    let axis_world = brick_global.rotation().mul_vec3(gizmo.axis);
    let view_dir = camera_transform.translation() - center_world;
    let center_screen = camera
        .world_to_viewport(camera_transform, center_world)
        .ok();
    let axis_tip_screen = camera
        .world_to_viewport(camera_transform, center_world + axis_world)
        .ok();
    let axis_screen = match (center_screen, axis_tip_screen) {
        (Some(center_screen), Some(axis_tip_screen)) => Some(axis_tip_screen - center_screen),
        _ => None,
    };
    if gizmo.tool == ToolState::Rotate {
        if let Some(axis_screen) = axis_screen {
            let axis_len = axis_screen.length();
            if axis_len > 2.0 {
                let axis_dir = axis_screen / axis_len;
                let to_cursor = cursor_pos - center_screen.unwrap();
                let angle = (axis_dir.x * to_cursor.y - axis_dir.y * to_cursor.x)
                    .atan2(axis_dir.dot(to_cursor));
                let last_angle = *drag_state.start_rotation_angle.get_or_insert(angle);
                let mut angle_delta = angle - last_angle;
                if angle_delta > std::f32::consts::PI {
                    angle_delta -= std::f32::consts::TAU;
                } else if angle_delta < -std::f32::consts::PI {
                    angle_delta += std::f32::consts::TAU;
                }
                drag_state.start_rotation_angle = Some(angle);
                let alignment = axis_world.dot(view_dir);
                let sign = if alignment >= 0.0 { 1.0 } else { -1.0 };
                let raw_delta = -angle_delta * sign;
                let applied_delta =
                    accumulate_snapped_rotation(&mut drag_state, raw_delta, &snap_config);
                let rot = Quat::from_axis_angle(gizmo.axis, applied_delta);
                for start in &drag_state.start_entities {
                    if let Ok((mut brick_transform, _, _, _, _, _, _)) = bricks.get_mut(start.entity) {
                        brick_transform.rotate_local(rot);
                    }
                }
                return;
            }
        }
        for drag in drags.read() {
            if drag.button != PointerButton::Primary {
                continue;
            }
            if let Some(rot) = compute_rotation_drag(
                drag.delta,
                center_world,
                axis_world,
                gizmo.axis,
                camera,
                camera_transform,
                window,
            ) {
                let (rot_axis, rot_angle) = rot.to_axis_angle();
                let raw_delta = if rot_axis.dot(gizmo.axis) < 0.0 {
                    -rot_angle
                } else {
                    rot_angle
                };
                let applied_delta =
                    accumulate_snapped_rotation(&mut drag_state, raw_delta, &snap_config);
                let rot = Quat::from_axis_angle(gizmo.axis, applied_delta);
                for start in &drag_state.start_entities {
                    if let Ok((mut brick_transform, _, _, _, _, _, _)) = bricks.get_mut(start.entity) {
                        brick_transform.rotate_local(rot);
                    }
                }
            }
        }
        return;
    }
    let displacement = if let Some(axis_screen) = axis_screen {
        let axis_len = axis_screen.length();
        let last_cursor = *drag_state.start_cursor.get_or_insert(cursor_pos);
        drag_state.start_cursor = Some(cursor_pos);
        if axis_len > 2.0 {
            let axis_dir = axis_screen / axis_len;
            (cursor_pos - last_cursor).dot(axis_dir) / axis_len
        } else {
            let units_per_pixel = {
                let right = camera_transform.right().as_vec3();
                let a = camera
                    .world_to_viewport(camera_transform, center_world)
                    .ok();
                let b = camera
                    .world_to_viewport(camera_transform, center_world + right)
                    .ok();
                match (a, b) {
                    (Some(a), Some(b)) => {
                        let pixel_len = (b - a).length();
                        if pixel_len > 1.0 {
                            1.0 / pixel_len
                        } else {
                            1.0
                        }
                    }
                    _ => 1.0,
                }
            };
            let alignment = axis_world.dot(view_dir);
            let sign = if alignment >= 0.0 { 1.0 } else { -1.0 };
            (cursor_pos.y - last_cursor.y) * units_per_pixel * sign
        }
    } else {
        return;
    };
    drag_state.accumulated_displacement += displacement;
    let snapped_displacement = apply_snap(drag_state.accumulated_displacement, &snap_config);
    match gizmo.tool {
        ToolState::Move => {
            let delta_world = axis_world * snapped_displacement;
            for start in &drag_state.start_entities {
                let new_global_translation = start.world_translation + delta_world;
                let (local_translation, _local_rotation, _local_scale) = world_to_local(
                    new_global_translation,
                    start.world_rotation,
                    start.world_scale,
                    start.parent_global.as_ref(),
                );
                if let Ok((mut brick_transform, _, _, _, _, _, _)) = bricks.get_mut(start.entity) {
                    brick_transform.translation = local_translation;
                }
            }
        }
        ToolState::Size => {
            let mirror = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
            for start in &drag_state.start_entities {
                if let Some(volume) = start.sound_volume {
                    let (local_translation, local_scale) = compute_sound_range_resize(
                        snapped_displacement,
                        start.world_scale,
                        start.world_translation,
                        start.world_rotation,
                        volume,
                        start.parent_global.as_ref(),
                    );
                    if let Ok((mut brick_transform, _, _, _, _, _, _)) =
                        bricks.get_mut(start.entity)
                    {
                        brick_transform.scale = local_scale;
                        brick_transform.translation = local_translation;
                    }
                    continue;
                }
                let (local_translation, local_scale) = compute_resize(
                    gizmo.axis,
                    snapped_displacement,
                    start.world_scale,
                    start.world_translation,
                    start.world_rotation,
                    start.parent_global.as_ref(),
                    mirror,
                    start.base_extents,
                );
                if let Ok((mut brick_transform, _, _, _, _, _, _)) = bricks.get_mut(start.entity) {
                    brick_transform.scale = local_scale;
                    brick_transform.translation = local_translation;
                }
            }
        }
        _ => {}
    }
}
pub fn handle_drag_end(
    mut drags: MessageReader<Pointer<DragEnd>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    gizmos: Query<&ToolGizmo>,
    bricks: Query<
        &Transform,
        Or<(
            With<Brick>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
        )>,
    >,
    mut drag_state: ResMut<DragState>,
    mut history: ResMut<UndoRedoHistory>,
) {
    let mut should_end = false;
    for _ in drags.read() {
        should_end = true;
    }
    if drag_state.active
        && (mouse_buttons.just_released(MouseButton::Left) || keys.just_pressed(KeyCode::Escape))
    {
        should_end = true;
    }
    if !should_end {
        return;
    }
    if let Some(gizmo_entity) = drag_state.gizmo_entity {
        if gizmos.get(gizmo_entity).is_ok() {
            let mut change_commands = Vec::new();
            for start in &drag_state.start_entities {
                if let Ok(final_transform) = bricks.get(start.entity) {
                    if start.local_transform != *final_transform {
                        change_commands.push(UndoCommand::TransformChange {
                            entity: start.entity,
                            old_transform: start.local_transform,
                            new_transform: *final_transform,
                        });
                    }
                }
            }
            history.push_commands(change_commands);
        }
    }
    drag_state.active = false;
    drag_state.gizmo_entity = None;
    drag_state.start_translation = None;
    drag_state.start_scale = None;
    drag_state.start_cursor = None;
    drag_state.start_rotation_angle = None;
    drag_state.start_entities.clear();
    drag_state.accumulated_displacement = 0.0;
    drag_state.accumulated_rotation = 0.0;
    drag_state.applied_rotation = 0.0;
}
