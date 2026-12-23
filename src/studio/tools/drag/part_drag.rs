use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use crate::common::game::bricks::components::Brick;
use crate::studio::tools::history::*;
use crate::studio::tools::selection::selection_modifier;
use crate::studio::tools::state::*;
use super::finish_transform_drag;
use super::math::*;
pub fn handle_part_drag_start(
    mut presses: MessageReader<Pointer<Press>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut contexts: bevy_egui::EguiContexts,
    viewport: Res<crate::studio::ui::EditorViewport>,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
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
    brick_parents: Query<(), With<Brick>>,
    billboards: Query<&ChildOf, With<crate::studio::sound_icons::SpatialSoundBillboard>>,
    selection: Res<Selection>,
    drag_state: Res<DragState>,
    mut part_drag_state: ResMut<PartDragState>,
    mut pending: Local<Option<(Entity, Vec2, std::time::Duration)>>,
) {
    if !mouse_buttons.pressed(MouseButton::Left)
        || keys.just_pressed(KeyCode::Escape)
        || selection_modifier(&keys)
        || drag_state.active
        || part_drag_state.active
        || *physics_state == crate::common::game::physics::PhysicsSimulationState::Running
        || !contexts.ctx_mut().is_ok_and(|ctx| viewport.allows_pointer(ctx))
    {
        *pending = None;
        presses.clear();
        return;
    }

    let now = time.elapsed();
    for press in presses.read() {
        let clicked = press.event_target();
        let target = billboards.get(clicked).map_or(clicked, ChildOf::parent);
        if press.button == PointerButton::Primary && selection.entity == Some(target) {
            *pending = Some((target, press.pointer_location.position, now));
        }
    }

    let Some((target, origin, pressed_at)) = *pending else { return };
    let Some(cursor) = windows.single().ok().and_then(Window::cursor_position) else { return };
    if now - pressed_at < std::time::Duration::from_millis(150)
        || cursor.distance(origin) < PART_DRAG_THRESHOLD_PX
    {
        return;
    }

    *pending = None;
    let Ok((_, _, parent, _, image, _, sound)) = bricks.get(target) else { return };
    if selection.entity != Some(target)
        || sound.is_some_and(|sound| !sound.spatial)
        || (image.is_some() && parent.is_some_and(|parent| brick_parents.contains(parent.parent())))
    {
        return;
    }
    part_drag_state.active = true;
    part_drag_state.dragged_entity = Some(target);
    part_drag_state.start_entities =
        capture_drag_starts(&selection, target, &bricks, &parent_global_query);
}
pub fn handle_part_drag(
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
            With<crate::common::game::tools::Tool>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
        )>,
    >,
    parent_query: Query<&ChildOf>,
    name_query: Query<&Name>,
    camera_query: Query<(&Camera, &GlobalTransform), With<bevy::camera_controller::free_camera::FreeCamera>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut raycast: MeshRayCast,
    snap_config: Res<SnapConfig>,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
) {
    if *physics_state == crate::common::game::physics::PhysicsSimulationState::Running {
        *part_drag_state = PartDragState::default();
        return;
    }
    if !part_drag_state.active {
        return;
    }
    let Some(dragged_entity) = part_drag_state.dragged_entity else {
        return;
    };
    let Ok((camera, camera_transform)) = camera_query.single() else {
        return;
    };
    let Ok(window) = windows.single() else { return };
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };
    if !camera
        .logical_viewport_rect()
        .is_some_and(|bounds| bounds.contains(cursor_pos))
    {
        return;
    }
    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_pos) else {
        return;
    };
    let (brick_rotation, brick_scale, shape, image_opt, mesh_opt, sound_opt) = {
        let Ok((_, brick_global, _, shape, image_opt, mesh_opt, sound_opt)) = bricks.get(dragged_entity) else {
            *part_drag_state = PartDragState::default();
            return;
        };
        (
            brick_global.rotation(),
            brick_global.scale(),
            shape,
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
        shape.map(|shape| shape.shape).unwrap_or_default().base_half_extents_world()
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
        *part_drag_state = PartDragState::default();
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
    mut transforms: Query<&mut Transform>,
    mut part_drag_state: ResMut<PartDragState>,
    mut history: ResMut<UndoRedoHistory>,
) {
    let pointer_ended = drags.read().fold(false, |ended, drag| {
        ended || drag.button == PointerButton::Primary
    });
    let cancel = keys.just_pressed(KeyCode::Escape);
    if part_drag_state.active && (cancel || pointer_ended || mouse_buttons.just_released(MouseButton::Left)) {
        finish_transform_drag(&part_drag_state.start_entities, &mut transforms, &mut history, cancel);
        *part_drag_state = PartDragState::default();
    }
}
