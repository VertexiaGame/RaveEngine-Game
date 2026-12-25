use bevy::prelude::*;
use crate::common::game::bricks::components::Brick;
use crate::studio::gizmos::ToolGizmo;
use crate::studio::tools::history::*;
use crate::studio::tools::state::*;
use super::math::*;
use super::snap::*;
use super::finish_transform_drag;
pub fn handle_drag_start(
    mut drags: MessageReader<Pointer<DragStart>>,
    gizmos: Query<(&ToolGizmo, &GlobalTransform)>,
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
            With<crate::common::game::tools::Tool>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
        )>,
    >,
    parent_global_query: DragParents,
    parents: Query<&ChildOf>,
    selection: Res<Selection>,
) {
    for drag in drags.read() {
        if drag.button != PointerButton::Primary {
            continue;
        }
        let target = drag.event_target();
        if let Ok((gizmo, global)) = gizmos.get(target) {
            drag_state.active = true;
            drag_state.gizmo_entity = Some(target);
            drag_state.tool_bounds = gizmo.tool_bounds;
            drag_state.start_cursor = None;
            drag_state.start_rotation_angle = None;
            drag_state.accumulated_displacement = 0.0;
            drag_state.accumulated_rotation = 0.0;
            drag_state.applied_rotation = 0.0;
            drag_state.start_entities =
                capture_drag_starts(&selection, gizmo.target, &bricks, &parent_global_query);
            drag_state.group_rotation =
                (gizmo.tool == ToolState::Rotate && drag_state.start_entities.len() > 1)
                    .then(|| GroupRotation {
                        pivot: global.translation(),
                        axis: global.up().as_vec3(),
                    });
            if drag_state.group_rotation.is_some() {
                let selected: bevy::ecs::entity::EntityHashSet =
                    drag_state.start_entities.iter().map(|start| start.entity).collect();
                drag_state.start_entities.retain(|start| {
                    !parents.iter_ancestors(start.entity).any(|parent| selected.contains(&parent))
                });
            }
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
            With<crate::common::game::tools::Tool>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
        )>,
    >,
    mut drag_state: ResMut<DragState>,
    camera_query: Query<(&Camera, &GlobalTransform), With<bevy::camera_controller::free_camera::FreeCamera>>,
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
        *drag_state = DragState::default();
        return;
    };
    let Ok((_brick_transform, brick_global, _, _, _, _, _)) = bricks.get(gizmo.target) else {
        *drag_state = DragState::default();
        return;
    };
    let Ok((camera, camera_transform)) = camera_query.single() else {
        return;
    };
    let Ok(window) = windows.single() else { return };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };
    let (center_world, axis_world) = if let Some(group) = drag_state.group_rotation {
        (group.pivot, group.axis)
    } else {
        let center = drag_state.tool_bounds
            .map_or_else(|| group_center(&drag_state.start_entities), |bounds| bounds.center);
        (center, brick_global.rotation() * gizmo.axis)
    };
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
        let raw_delta = if let (Some(axis_screen), Some(center_screen)) = (axis_screen, center_screen)
            && axis_screen.length_squared() > 4.0
        {
            drags.clear();
            let axis_dir = axis_screen.normalize();
            let to_cursor = cursor_pos - center_screen;
            let angle = (axis_dir.x * to_cursor.y - axis_dir.y * to_cursor.x)
                .atan2(axis_dir.dot(to_cursor));
            let last_angle = drag_state.start_rotation_angle.replace(angle).unwrap_or(angle);
            let mut delta = angle - last_angle;
            if delta > std::f32::consts::PI {
                delta -= std::f32::consts::TAU;
            } else if delta < -std::f32::consts::PI {
                delta += std::f32::consts::TAU;
            }
            if axis_world.dot(view_dir) >= 0.0 { -delta } else { delta }
        } else {
            drags.read()
                .filter(|drag| {
                    drag.button == PointerButton::Primary && drag.event_target() == gizmo_entity
                })
                .filter_map(|drag| compute_rotation_drag(
                    drag.delta, center_world, axis_world, gizmo.axis, camera, camera_transform, window,
                ))
                .map(|rotation| {
                    let (axis, angle) = rotation.to_axis_angle();
                    if axis.dot(gizmo.axis) < 0.0 { -angle } else { angle }
                })
                .sum()
        };
        let applied = accumulate_snapped_rotation(&mut drag_state, raw_delta, &snap_config);
        if applied != 0.0 {
            if let Some(group) = drag_state.group_rotation {
                let angle = drag_state.applied_rotation;
                let rotation = Quat::from_axis_angle(group.axis, angle);
                for start in &drag_state.start_entities {
                    if let Ok((mut transform, ..)) = bricks.get_mut(start.entity) {
                        if angle == 0.0 {
                            *transform = start.local_transform;
                        } else {
                            rotate_group_member(&mut transform, start, group.pivot, rotation);
                        }
                    }
                }
            } else {
                let rotation = Quat::from_axis_angle(gizmo.axis, applied);
                for start in &drag_state.start_entities {
                    if let Ok((mut transform, ..)) = bricks.get_mut(start.entity) {
                        if let Some(bounds) = drag_state.tool_bounds.filter(|_| start.entity == gizmo.target) {
                            rotate_tool(&mut transform, start, bounds, rotation);
                        } else {
                            transform.rotate_local(rotation);
                        }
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
                let (local_translation, local_scale) = if let Some(bounds) =
                    drag_state.tool_bounds.filter(|_| start.entity == gizmo.target)
                {
                    resize_tool(start, bounds, gizmo.axis, snapped_displacement, mirror)
                } else {
                    compute_resize(
                        gizmo.axis,
                        snapped_displacement,
                        start.world_scale,
                        start.world_translation,
                        start.world_rotation,
                        start.parent_global.as_ref(),
                        mirror,
                        start.base_extents,
                    )
                };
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
    mut transforms: Query<&mut Transform>,
    mut drag_state: ResMut<DragState>,
    mut history: ResMut<UndoRedoHistory>,
) {
    let pointer_ended = drags.read().fold(false, |ended, drag| {
        ended || drag.button == PointerButton::Primary
    });
    let cancel = keys.just_pressed(KeyCode::Escape);
    if drag_state.active && (cancel || pointer_ended || mouse_buttons.just_released(MouseButton::Left)) {
        finish_transform_drag(&drag_state.start_entities, &mut transforms, &mut history, cancel);
        *drag_state = DragState::default();
    }
}
