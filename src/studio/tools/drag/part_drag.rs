use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use crate::common::game::bricks::components::Brick;
use crate::studio::gizmos::ToolGizmo;
use crate::studio::tools::history::*;
use crate::studio::tools::state::*;
use super::math::*;
pub fn handle_part_drag_start(
    mut drags: MessageReader<Pointer<DragStart>>,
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
    brick_parents: Query<(), With<Brick>>,
    billboards: Query<&ChildOf, With<crate::studio::sound_icons::SpatialSoundBillboard>>,
    gizmos: Query<&ToolGizmo>,
    mut selection: ResMut<Selection>,
    mut part_drag_state: ResMut<PartDragState>,
) {
    for drag in drags.read() {
        if drag.button != PointerButton::Primary {
            continue;
        }
        let clicked = drag.event_target();
        let target = billboards
            .get(clicked)
            .map(|co| co.parent())
            .unwrap_or(clicked);
        if gizmos.get(clicked).is_ok() {
            continue;
        }
        let Ok((_, _, child_of_opt, _, image_opt, _, sound_opt)) = bricks.get(target) else {
            continue;
        };
        if sound_opt.is_some_and(|s| !s.spatial) {
            continue;
        }
        if image_opt.is_some() && child_of_opt.is_some_and(|co| brick_parents.contains(co.parent()))
        {
            continue;
        }
        if !selection.entities.contains(&target) {
            selection.entity = Some(target);
            selection.entities = vec![target];
            selection.workspace_selected = false;
            selection.players_selected = false;
            continue;
        }
        part_drag_state.active = true;
        part_drag_state.dragged_entity = Some(target);
        part_drag_state.press_cursor = Some(drag.pointer_location.position);
        part_drag_state.start_entities =
            capture_drag_starts(&selection, target, &bricks, &parent_global_query);
    }
}
pub fn handle_part_drag(
    mut drags: MessageReader<Pointer<Drag>>,
    mut part_drag_state: ResMut<PartDragState>,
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
    parent_query: Query<&ChildOf>,
    name_query: Query<&Name>,
    camera_query: Query<(&Camera, &GlobalTransform)>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut raycast: MeshRayCast,
    snap_config: Res<SnapConfig>,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
) {
    if *physics_state == crate::common::game::physics::PhysicsSimulationState::Running {
        part_drag_state.active = false;
        part_drag_state.press_cursor = None;
        part_drag_state.start_entities.clear();
        return;
    }
    if !part_drag_state.active {
        return;
    }
    let Some(dragged_entity) = part_drag_state.dragged_entity else {
        return;
    };
    let Some((camera, camera_transform)) = camera_query.iter().next() else {
        return;
    };
    let Ok(window) = windows.single() else { return };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };
    if part_drag_state
        .press_cursor
        .is_some_and(|press| cursor_pos.distance(press) < PART_DRAG_THRESHOLD_PX)
    {
        return;
    }
    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_pos) else {
        return;
    };
    for _ in drags.read() {}
    let (brick_rotation, brick_scale, image_opt, mesh_opt, sound_opt) = {
        let Ok((_, brick_global, _, _, image_opt, mesh_opt, sound_opt)) = bricks.get(dragged_entity) else {
            part_drag_state.active = false;
            part_drag_state.dragged_entity = None;
            part_drag_state.press_cursor = None;
            part_drag_state.start_entities.clear();
            return;
        };
        (
            brick_global.rotation(),
            brick_global.scale(),
            image_opt,
            mesh_opt,
            sound_opt,
        )
    };
    let base_extents = if sound_opt.is_some() {
        Vec3::splat(0.5 * crate::studio::sound_icons::SOUND_ICON_SCALE)
    } else if image_opt.is_some() || mesh_opt.is_some() {
        Vec3::splat(0.5)
    } else {
        Vec3::new(2.0 * 0.28, 0.5 * 0.28, 1.0 * 0.28)
    };
    let scaled_half_extents = base_extents * brick_scale;
    let local_x = brick_rotation.mul_vec3(Vec3::X);
    let local_y = brick_rotation.mul_vec3(Vec3::Y);
    let local_z = brick_rotation.mul_vec3(Vec3::Z);
    let world_half_extents = Vec3::new(
        local_x.x.abs() * scaled_half_extents.x
            + local_y.x.abs() * scaled_half_extents.y
            + local_z.x.abs() * scaled_half_extents.z,
        local_x.y.abs() * scaled_half_extents.x
            + local_y.y.abs() * scaled_half_extents.y
            + local_z.y.abs() * scaled_half_extents.z,
        local_x.z.abs() * scaled_half_extents.x
            + local_y.z.abs() * scaled_half_extents.y
            + local_z.z.abs() * scaled_half_extents.z,
    );
    let dragged_set: std::collections::HashSet<Entity> = part_drag_state
        .start_entities
        .iter()
        .map(|s| s.entity)
        .collect();
    let filter_func = |entity: Entity| {
        !dragged_set.contains(&entity)
            && !is_descendant_of(entity, dragged_entity, &parent_query)
            && (bricks.contains(entity)
                || name_query
                    .get(entity)
                    .map_or(false, |n| n.as_str() == "Baseplate"))
    };
    let raycast_settings = MeshRayCastSettings {
        filter: &filter_func,
        ..default()
    };
    let hits = raycast.cast_ray(ray, &raycast_settings);
    let mut target_world_translation = if let Some((_hit_entity, hit)) = hits.first() {
        let hit_point = hit.point;
        let hit_normal = hit.normal.normalize();
        let proj_x = hit_normal.dot(local_x).abs() * scaled_half_extents.x;
        let proj_y = hit_normal.dot(local_y).abs() * scaled_half_extents.y;
        let proj_z = hit_normal.dot(local_z).abs() * scaled_half_extents.z;
        let total_offset = proj_x + proj_y + proj_z;
        hit_point + hit_normal * total_offset
    } else {
        let plane_y = world_half_extents.y;
        if ray.direction.y.abs() > 0.001 {
            let t = (plane_y - ray.origin.y) / ray.direction.y;
            if t > 0.0 && t < 1000.0 {
                ray.origin + ray.direction * t
            } else {
                return;
            }
        } else {
            return;
        }
    };
    if snap_config.enabled && snap_config.distance > 0.0 {
        let snap_interval = snap_config.distance * 0.28;
        target_world_translation.x =
            ((target_world_translation.x - world_half_extents.x) / snap_interval).round()
                * snap_interval
                + world_half_extents.x;
        target_world_translation.z =
            ((target_world_translation.z - world_half_extents.z) / snap_interval).round()
                * snap_interval
                + world_half_extents.x;
        target_world_translation.y =
            ((target_world_translation.y - world_half_extents.y) / snap_interval).round()
                * snap_interval
                + world_half_extents.y;
        if target_world_translation.y < world_half_extents.y {
            target_world_translation.y = world_half_extents.y;
        }
    }
    let Some(dragged_start) = part_drag_state
        .start_entities
        .iter()
        .find(|s| s.entity == dragged_entity)
    else {
        part_drag_state.active = false;
        part_drag_state.dragged_entity = None;
        part_drag_state.press_cursor = None;
        part_drag_state.start_entities.clear();
        return;
    };
    let delta = target_world_translation - dragged_start.world_translation;
    for start in &part_drag_state.start_entities {
        let new_world_translation = start.world_translation + delta;
        let (local_translation, _local_rotation, _local_scale) = world_to_local(
            new_world_translation,
            start.world_rotation,
            start.world_scale,
            start.parent_global.as_ref(),
        );
        if let Ok((mut brick_transform, _, _, _, _, _, _)) = bricks.get_mut(start.entity) {
            brick_transform.translation = local_translation;
        }
    }
}
pub fn handle_part_drag_end(
    mut drags: MessageReader<Pointer<DragEnd>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    bricks: Query<
        &Transform,
        Or<(
            With<Brick>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
        )>,
    >,
    mut part_drag_state: ResMut<PartDragState>,
    mut history: ResMut<UndoRedoHistory>,
) {
    let mut should_end = false;
    for _ in drags.read() {
        should_end = true;
    }
    if part_drag_state.active
        && (mouse_buttons.just_released(MouseButton::Left) || keys.just_pressed(KeyCode::Escape))
    {
        should_end = true;
    }
    if !should_end {
        return;
    }
    let mut change_commands = Vec::new();
    for start in &part_drag_state.start_entities {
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
    part_drag_state.active = false;
    part_drag_state.dragged_entity = None;
    part_drag_state.press_cursor = None;
    part_drag_state.start_entities.clear();
}
