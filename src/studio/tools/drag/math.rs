use bevy::prelude::*;
use crate::common::game::bricks::components::Brick;
use crate::studio::tools::state::*;

pub(crate) type DragParents<'w, 's> = Query<'w, 's, (
    &'static GlobalTransform,
    Option<&'static ChildOf>,
    Has<crate::common::game::tools::Tool>,
    Has<Brick>,
)>;

pub(crate) fn world_to_local(
    world_translation: Vec3,
    world_rotation: Quat,
    world_scale: Vec3,
    parent_transform: Option<&Transform>,
) -> (Vec3, Quat, Vec3) {
    if let Some(parent) = parent_transform {
        let parent_rotation = parent.rotation;
        let parent_translation = parent.translation;
        let local_scale = world_scale / parent.scale;
        let local_rotation = parent_rotation.inverse() * world_rotation;
        let local_translation = parent_rotation
            .inverse()
            .mul_vec3(world_translation - parent_translation) / parent.scale;
        (local_translation, local_rotation, local_scale)
    } else {
        (world_translation, world_rotation, world_scale)
    }
}
pub(crate) fn capture_drag_starts(
    selection: &Selection,
    gizmo_target: Entity,
    bricks: &Query<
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
    parent_global_query: &DragParents,
) -> Vec<DragStartData> {
    let mut entities: Vec<Entity> = selection.entities.clone();
    if !entities.contains(&gizmo_target) {
        entities.push(gizmo_target);
    }
    let mut starts = Vec::new();
    for entity in entities {
        let Ok((local_transform, global_transform, child_of_opt, shape_opt, image_opt, mesh_opt, sound_opt)) =
            bricks.get(entity)
        else {
            continue;
        };
        let parent = child_of_opt.map(ChildOf::parent);
        let ancestors = || std::iter::successors(parent, |entity| {
            parent_global_query.get(*entity).ok()?.1.map(ChildOf::parent)
        });
        if selection.entities.len() > 1 && ancestors().any(|ancestor| {
            selection.entities.contains(&ancestor)
                && parent_global_query.get(ancestor).is_ok_and(|(_, _, tool, _)| tool)
        }) {
            continue;
        }
        if image_opt.is_some()
            && child_of_opt.is_some_and(|parent| {
                bricks.get(parent.parent()).is_ok_and(|(_, _, _, shape, ..)| shape.is_some())
            })
        {
            continue;
        }
        let parent_global = parent
            .and_then(|parent| parent_global_query.get(parent).ok())
            .map(|(pose, ..)| {
                let mut transform = pose.compute_transform();
                if ancestors().last().is_some_and(|root| {
                    parent_global_query.get(root).is_ok_and(|(_, parent, _, brick)| {
                        parent.is_none() && brick
                    })
                }) {
                    transform.scale = Vec3::ONE;
                }
                transform
            });
        let base_extents = if sound_opt.is_some() {
            Vec3::splat(0.5 * crate::studio::sound_icons::SOUND_ICON_SCALE)
        } else if image_opt.is_some() || mesh_opt.is_some() {
            Vec3::splat(0.5)
        } else {
            match shape_opt
                .map(|s| s.shape)
                .unwrap_or(crate::common::game::bricks::components::BrickShape::Block)
            {
                crate::common::game::bricks::components::BrickShape::Block => {
                    Vec3::new(2.0 * 0.28, 0.5 * 0.28, 1.0 * 0.28)
                }
                crate::common::game::bricks::components::BrickShape::Sphere => {
                    Vec3::splat(1.0 * 0.28)
                }
                shape => shape.base_half_extents_world(),
            }
        };
        let world_rotation = global_transform.rotation();
        let world_scale = global_transform.scale();
        let scaled = base_extents * world_scale;
        let local_x = world_rotation.mul_vec3(Vec3::X);
        let local_y = world_rotation.mul_vec3(Vec3::Y);
        let local_z = world_rotation.mul_vec3(Vec3::Z);
        let world_half_extents = Vec3::new(
            local_x.x.abs() * scaled.x + local_y.x.abs() * scaled.y + local_z.x.abs() * scaled.z,
            local_x.y.abs() * scaled.x + local_y.y.abs() * scaled.y + local_z.y.abs() * scaled.z,
            local_x.z.abs() * scaled.x + local_y.z.abs() * scaled.y + local_z.z.abs() * scaled.z,
        );
        starts.push(DragStartData {
            entity,
            local_transform: *local_transform,
            world_translation: global_transform.translation(),
            world_rotation,
            world_scale,
            world_half_extents,
            base_extents,
            parent_global,
            sound_volume: match sound_opt {
                Some(s) if s.spatial => Some(s.volume),
                _ => None,
            },
        });
    }
    starts
}
pub(crate) fn group_center(starts: &[DragStartData]) -> Vec3 {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for start in starts {
        min = min.min(start.world_translation - start.world_half_extents);
        max = max.max(start.world_translation + start.world_half_extents);
    }
    if starts.is_empty() {
        Vec3::ZERO
    } else {
        (min + max) * 0.5
    }
}
pub(crate) fn compute_rotation_drag(
    delta: Vec2,
    center_world: Vec3,
    axis_world: Vec3,
    gizmo_axis: Vec3,
    camera: &Camera,
    camera_transform: &GlobalTransform,
    window: &Window,
) -> Option<Quat> {
    let center_screen = camera
        .world_to_viewport(camera_transform, center_world)
        .ok()?;
    let cursor_pos = window
        .cursor_position()
        .unwrap_or(center_screen + Vec2::new(100.0, 0.0));
    let to_cursor = cursor_pos - center_screen;
    let tangent = if to_cursor.length_squared() > 1.0 {
        Vec2::new(-to_cursor.y, to_cursor.x).normalize()
    } else {
        Vec2::new(1.0, 0.0)
    };
    let drag_amount = delta.dot(tangent);
    let to_camera = camera_transform.translation() - center_world;
    let alignment = axis_world.dot(to_camera);
    let sign = if alignment >= 0.0 { 1.0 } else { -1.0 };
    let rotation_speed = 0.01;
    let angle = -drag_amount * rotation_speed * sign;
    Some(Quat::from_axis_angle(gizmo_axis, angle))
}
pub(crate) fn compute_resize(
    gizmo_axis: Vec3,
    snapped_displacement: f32,
    start_scale: Vec3,
    start_translation: Vec3,
    brick_rotation: Quat,
    parent_transform: Option<&Transform>,
    mirror: bool,
    base_extents: Vec3,
) -> (Vec3, Vec3) {
    let axis_abs = gizmo_axis.abs();
    let base_dimension = axis_abs * base_extents * 2.0;
    let base_dim_scalar = base_dimension.length();
    let mut total_delta_scale = if base_dim_scalar > 0.0 {
        snapped_displacement / base_dim_scalar
    } else {
        0.0
    };
    if mirror {
        total_delta_scale *= 2.0;
    }
    let new_global_scale = (start_scale + axis_abs * total_delta_scale).max(Vec3::splat(0.1));
    let actual_delta_scale = new_global_scale - start_scale;
    let translation_delta = if mirror {
        Vec3::ZERO
    } else {
        gizmo_axis * actual_delta_scale * base_extents
    };
    let final_translation_delta = brick_rotation.mul_vec3(translation_delta);
    let new_global_translation = start_translation + final_translation_delta;
    let (local_translation, _local_rotation, local_scale) = world_to_local(
        new_global_translation,
        brick_rotation,
        new_global_scale,
        parent_transform,
    );
    (local_translation, local_scale)
}
pub(crate) fn rotate_group_member(
    transform: &mut Transform,
    start: &DragStartData,
    pivot: Vec3,
    rotation: Quat,
) {
    let (translation, rotation, _) = world_to_local(
        pivot + rotation * (start.world_translation - pivot),
        rotation * start.world_rotation,
        start.world_scale,
        start.parent_global.as_ref(),
    );
    transform.translation = translation;
    transform.rotation = rotation;
}

pub(crate) fn rotate_tool(
    transform: &mut Transform,
    start: &DragStartData,
    bounds: crate::studio::gizmos::ToolBounds,
    rotation: Quat,
) {
    let pivot = world_to_local(bounds.center, start.world_rotation, start.world_scale, start.parent_global.as_ref()).0;
    let offset = start.local_transform.rotation.inverse() * (start.local_transform.translation - pivot);
    transform.rotate_local(rotation);
    transform.translation = pivot + transform.rotation * offset;
}

pub(crate) fn resize_tool(
    start: &DragStartData,
    bounds: crate::studio::gizmos::ToolBounds,
    axis: Vec3,
    displacement: f32,
    mirror: bool,
) -> (Vec3, Vec3) {
    let parent = start.parent_global.as_ref();
    let (new_center, scale) = compute_resize(
        axis,
        displacement,
        start.world_scale,
        bounds.center,
        start.world_rotation,
        parent,
        mirror,
        bounds.half_extents / start.world_scale.abs().max(Vec3::splat(f32::EPSILON)),
    );
    let center = world_to_local(bounds.center, start.world_rotation, start.world_scale, parent).0;
    let local = start.local_transform;
    let offset = local.rotation.inverse() * (local.translation - center);
    (new_center + local.rotation * (offset * (scale / local.scale)), scale)
}

#[cfg(test)]
#[test]
fn group_rotation_preserves_the_relative_pose_of_differently_oriented_parts() {
    let pivot = Vec3::new(1.0, 2.0, 3.0);
    let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    let parent = Transform::from_xyz(3.0, 0.0, 1.0).with_rotation(turn);
    let local = Transform::from_xyz(0.0, 2.0, -4.0)
        .with_rotation(Quat::from_rotation_x(0.4))
        .with_scale(Vec3::new(1.0, 2.0, 3.0));
    let world = parent.mul_transform(local);
    let start = DragStartData {
        entity: Entity::PLACEHOLDER,
        local_transform: local,
        world_translation: world.translation,
        world_rotation: world.rotation,
        world_scale: world.scale,
        world_half_extents: Vec3::ONE,
        base_extents: Vec3::ONE,
        parent_global: Some(parent),
        sound_volume: None,
    };
    let other_start = DragStartData {
        local_transform: Transform::from_translation(pivot + Vec3::X * 2.0),
        world_translation: pivot + Vec3::X * 2.0,
        world_rotation: Quat::IDENTITY,
        world_scale: Vec3::ONE,
        parent_global: None,
        ..start
    };

    let mut rotated = local;
    let mut other = other_start.local_transform;
    rotate_group_member(&mut rotated, &start, pivot, turn);
    rotate_group_member(&mut other, &other_start, pivot, turn);

    let rotated_world = parent.mul_transform(rotated);
    assert!(other.translation.abs_diff_eq(pivot - Vec3::Z * 2.0, 1e-5));
    assert!((rotated_world.translation - other.translation).abs_diff_eq(
        turn * (world.translation - other_start.world_translation),
        1e-5,
    ));
    assert!((other.rotation.inverse() * rotated_world.rotation).abs_diff_eq(world.rotation, 1e-5));
    assert_eq!(rotated.scale, local.scale);
}

#[cfg(test)]
#[test]
fn tool_rotation_and_resize_use_the_visible_geometry_as_the_pivot() {
    use crate::studio::gizmos::ToolBounds;

    let start = DragStartData {
        entity: Entity::PLACEHOLDER,
        local_transform: Transform::IDENTITY,
        world_translation: Vec3::ZERO,
        world_rotation: Quat::IDENTITY,
        world_scale: Vec3::ONE,
        world_half_extents: Vec3::ZERO,
        base_extents: Vec3::ZERO,
        parent_global: None,
        sound_volume: None,
    };
    let bounds = ToolBounds { center: Vec3::X * 2.0, half_extents: Vec3::splat(0.5) };
    let mut rotated = Transform::IDENTITY;
    rotate_tool(&mut rotated, &start, bounds, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
    assert!(rotated.transform_point(bounds.center).abs_diff_eq(bounds.center, 1e-5));

    let (translation, scale) = resize_tool(&start, bounds, Vec3::X, 1.0, false);
    let resized = Transform::from_translation(translation).with_scale(scale);
    assert_eq!(resized.transform_point(Vec3::X * 1.5), Vec3::X * 1.5);
    assert_eq!(resized.transform_point(Vec3::X * 2.5), Vec3::X * 3.5);
}

pub(crate) fn compute_sound_range_resize(
    snapped_displacement: f32,
    start_scale: Vec3,
    start_translation: Vec3,
    start_rotation: Quat,
    start_volume: f32,
    parent_transform: Option<&Transform>,
) -> (Vec3, Vec3) {
    let base = crate::common::game::assets::components::Sound::clamp_volume(start_volume) * 0.28;
    if !(base > 1e-4) {
        let uniform = (start_scale.max_element() + snapped_displacement * 0.5).max(0.1);
        let new_global_scale = Vec3::splat(uniform);
        let (local_translation, _, local_scale) = world_to_local(
            start_translation,
            start_rotation,
            new_global_scale,
            parent_transform,
        );
        return (local_translation, local_scale);
    }
    let current_radius = base * start_scale.max_element().max(0.01);
    let new_radius = (current_radius + snapped_displacement).max(0.5);
    let new_uniform = (new_radius / base).max(0.1);
    let new_global_scale = Vec3::splat(new_uniform);
    let (local_translation, _, local_scale) = world_to_local(
        start_translation,
        start_rotation,
        new_global_scale,
        parent_transform,
    );
    (local_translation, local_scale)
}
pub(crate) fn is_descendant_of(entity: Entity, ancestor: Entity, parent_query: &Query<&ChildOf>) -> bool {
    let mut current = entity;
    while let Ok(child_of) = parent_query.get(current) {
        let parent_entity = child_of.parent();
        if parent_entity == ancestor {
            return true;
        }
        current = parent_entity;
    }
    false
}
