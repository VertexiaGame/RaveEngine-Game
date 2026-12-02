use super::assets::{configuration_changed, ensure_gizmo_assets};
use super::components::{GizmoAssets, GizmoConfiguration, ToolGizmo};
use crate::common::game::bricks::components::Brick;
use crate::studio::tools::{DragState, HoverState, Selection, ToolState};
use bevy::picking::mesh_picking::ray_cast::SimplifiedMesh;
use bevy::prelude::*;
pub(crate) fn update_gizmos(
    mut commands: Commands,
    selection: Res<Selection>,
    tool_state: Res<State<ToolState>>,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    gizmos: Query<Entity, With<ToolGizmo>>,
    image_children: Query<Option<&ChildOf>, With<crate::common::game::assets::components::Image>>,
    bricks: Query<(), With<Brick>>,
    sounds: Query<&crate::common::game::assets::components::Sound>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut gizmo_assets: Local<Option<GizmoAssets>>,
    mut previous_configuration: Local<Option<GizmoConfiguration>>,
) {
    let playtesting_active = playtest.map_or(false, |p| p.active);
    let configuration = GizmoConfiguration {
        selected_entity: selection.entity,
        tool: *tool_state.get(),
        physics_state: *physics_state,
        playtesting: playtesting_active,
    };
    if !configuration_changed(&mut previous_configuration, configuration) {
        return;
    }
    if playtesting_active {
        for entity in &gizmos {
            commands.entity(entity).despawn();
        }
        return;
    }
    for entity in &gizmos {
        commands.entity(entity).despawn();
    }
    if *physics_state == crate::common::game::physics::PhysicsSimulationState::Running {
        return;
    }
    let Some(selected_entity) = selection.entity else {
        return;
    };
    let tool = *tool_state.get();
    if tool == ToolState::None {
        return;
    }
    if let Ok(Some(child_of)) = image_children.get(selected_entity) {
        if bricks.get(child_of.parent()).is_ok() {
            return;
        }
    }
    if let Ok(sound) = sounds.get(selected_entity) {
        if !sound.spatial {
            return;
        }
        if tool == ToolState::Rotate {
            return;
        }
    }
    let assets = ensure_gizmo_assets(&mut gizmo_assets, &mut meshes, &mut materials);
    let [mat_x, mat_y, mat_z] = &assets.materials;
    let axes = [
        (Vec3::X, mat_x.clone()),
        (-Vec3::X, mat_x.clone()),
        (Vec3::Y, mat_y.clone()),
        (-Vec3::Y, mat_y.clone()),
        (Vec3::Z, mat_z.clone()),
        (-Vec3::Z, mat_z.clone()),
    ];
    match tool {
        ToolState::Move => {
            for (axis, mat) in axes {
                commands.spawn((
                    Mesh3d(assets.move_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::default(),
                    ToolGizmo {
                        axis,
                        tool,
                        target: selected_entity,
                    },
                    Pickable::default(),
                    bevy::camera::visibility::RenderLayers::layer(1),
                ));
            }
        }
        ToolState::Size => {
            for (axis, mat) in axes {
                commands.spawn((
                    Mesh3d(assets.size_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::default(),
                    ToolGizmo {
                        axis,
                        tool,
                        target: selected_entity,
                    },
                    Pickable::default(),
                    bevy::camera::visibility::RenderLayers::layer(1),
                ));
            }
        }
        ToolState::Rotate => {
            let rot_axes = [
                (Vec3::X, mat_x.clone()),
                (Vec3::Y, mat_y.clone()),
                (Vec3::Z, mat_z.clone()),
            ];
            for (axis, mat) in rot_axes {
                commands.spawn((
                    Mesh3d(assets.rotate_mesh.clone()),
                    SimplifiedMesh(assets.rotate_pick_mesh.clone()),
                    MeshMaterial3d(mat),
                    Transform::default(),
                    ToolGizmo {
                        axis,
                        tool,
                        target: selected_entity,
                    },
                    Pickable::default(),
                    bevy::camera::visibility::RenderLayers::layer(1),
                ));
            }
        }
        _ => {}
    }
}
pub fn sync_gizmos(
    mut gizmos: Query<(Entity, &mut Transform, &ToolGizmo)>,
    bricks: Query<
        (
            &GlobalTransform,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
        ),
        With<Brick>,
    >,
    images: Query<
        (&GlobalTransform, Option<&ChildOf>),
        (
            With<crate::common::game::assets::components::Image>,
            Without<Brick>,
        ),
    >,
    meshes: Query<
        &GlobalTransform,
        (
            With<crate::common::game::assets::components::Mesh>,
            Without<Brick>,
            Without<crate::common::game::assets::components::Image>,
        ),
    >,
    sounds: Query<
        (&GlobalTransform, &crate::common::game::assets::components::Sound),
        (
            With<crate::common::game::assets::components::Sound>,
            Without<Brick>,
            Without<crate::common::game::assets::components::Image>,
            Without<crate::common::game::assets::components::Mesh>,
        ),
    >,
    camera_query: Query<&GlobalTransform, (With<Camera3d>, Without<ToolGizmo>, Without<Brick>)>,
    selection: Res<Selection>,
    hover_state: Res<HoverState>,
    drag_state: Res<DragState>,
) {
    let camera_pos = camera_query
        .iter()
        .next()
        .map(|t| t.translation())
        .unwrap_or(Vec3::ZERO);
    for (entity, mut transform, gizmo) in &mut gizmos {
        if let Ok((brick_global, _)) = bricks.get(gizmo.target) {
            let (group_center, group_half) = match selection_bounds(&selection.entities, &bricks) {
                Some((min, max)) => ((min + max) * 0.5, (max - min) * 0.5),
                None => (brick_global.translation(), Vec3::ZERO),
            };
            place_gizmo(
                &mut transform,
                gizmo,
                group_center,
                group_half,
                brick_global.rotation(),
                camera_pos,
                entity,
                &hover_state,
                &drag_state,
            );
            continue;
        }
        if let Ok((image_global, image_child_of)) = images.get(gizmo.target) {
            if image_child_of.is_some_and(|co| bricks.contains(co.parent())) {
                continue;
            }
            place_gizmo(
                &mut transform,
                gizmo,
                image_global.translation(),
                image_world_half_extents(image_global),
                image_global.rotation(),
                camera_pos,
                entity,
                &hover_state,
                &drag_state,
            );
            continue;
        }
        if let Ok(mesh_global) = meshes.get(gizmo.target) {
            place_gizmo(
                &mut transform,
                gizmo,
                mesh_global.translation(),
                image_world_half_extents(mesh_global),
                mesh_global.rotation(),
                camera_pos,
                entity,
                &hover_state,
                &drag_state,
            );
            continue;
        }
        if let Ok((sound_global, sound)) = sounds.get(gizmo.target) {
            if !sound.spatial {
                continue;
            }
            let icon_half = image_world_half_extents(sound_global)
                * crate::studio::sound_icons::SOUND_ICON_SCALE;
            let half = if gizmo.tool == ToolState::Size {
                let radius = crate::studio::sound_icons::spatial_range_radius(
                    sound,
                    sound_global.scale(),
                );
                if radius > 0.5 {
                    Vec3::splat(radius)
                } else {
                    icon_half
                }
            } else {
                icon_half
            };
            place_gizmo(
                &mut transform,
                gizmo,
                sound_global.translation(),
                half,
                sound_global.rotation(),
                camera_pos,
                entity,
                &hover_state,
                &drag_state,
            );
        }
    }
}
fn place_gizmo(
    transform: &mut Transform,
    gizmo: &ToolGizmo,
    group_center: Vec3,
    group_half: Vec3,
    global_rotation: Quat,
    camera_pos: Vec3,
    entity: Entity,
    hover_state: &HoverState,
    drag_state: &DragState,
) {
    let face_offset = gizmo.axis.abs().dot(group_half);
    let dist = camera_pos.distance(group_center);
    let distance_scale = (dist / 17.32).min(2.5);
    let base_scale = distance_scale;
    if gizmo.tool == ToolState::Rotate {
        transform.translation = group_center;
    } else {
        let offset = face_offset + 0.6 * distance_scale;
        transform.translation = group_center + global_rotation.mul_vec3(gizmo.axis * offset);
    }
    transform.rotation = global_rotation * Quat::from_rotation_arc(Vec3::Y, gizmo.axis);
    let is_hovered = hover_state.hovered_gizmo == Some(entity);
    let is_dragged = drag_state.active && drag_state.gizmo_entity == Some(entity);
    let state_multiplier = if is_hovered || is_dragged {
        if gizmo.tool == ToolState::Rotate {
            1.02
        } else {
            1.3
        }
    } else {
        1.0
    };
    transform.scale = Vec3::splat(base_scale * state_multiplier);
}
fn image_world_half_extents(global: &GlobalTransform) -> Vec3 {
    let rotation = global.rotation();
    let scaled = Vec3::splat(0.5) * global.scale();
    let local_x = rotation.mul_vec3(Vec3::X);
    let local_y = rotation.mul_vec3(Vec3::Y);
    let local_z = rotation.mul_vec3(Vec3::Z);
    Vec3::new(
        local_x.x.abs() * scaled.x + local_y.x.abs() * scaled.y + local_z.x.abs() * scaled.z,
        local_x.y.abs() * scaled.x + local_y.y.abs() * scaled.y + local_z.y.abs() * scaled.z,
        local_x.z.abs() * scaled.x + local_y.z.abs() * scaled.y + local_z.z.abs() * scaled.z,
    )
}
pub(crate) fn selection_bounds(
    entities: &[Entity],
    bricks: &Query<
        (
            &GlobalTransform,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
        ),
        With<Brick>,
    >,
) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    let mut any = false;
    for &entity in entities {
        if let Ok((global, shape_opt)) = bricks.get(entity) {
            let shape = shape_opt
                .map(|s| s.shape)
                .unwrap_or(crate::common::game::bricks::components::BrickShape::Block);
            let base_extents = shape.base_half_extents_world();
            let pos = global.translation();
            let rot = global.rotation();
            let scale = global.scale();
            let scaled = base_extents * scale;
            let local_x = rot.mul_vec3(Vec3::X);
            let local_y = rot.mul_vec3(Vec3::Y);
            let local_z = rot.mul_vec3(Vec3::Z);
            let half = Vec3::new(
                local_x.x.abs() * scaled.x
                    + local_y.x.abs() * scaled.y
                    + local_z.x.abs() * scaled.z,
                local_x.y.abs() * scaled.x
                    + local_y.y.abs() * scaled.y
                    + local_z.y.abs() * scaled.z,
                local_x.z.abs() * scaled.x
                    + local_y.z.abs() * scaled.y
                    + local_z.z.abs() * scaled.z,
            );
            min = min.min(pos - half);
            max = max.max(pos + half);
            any = true;
        }
    }
    if any { Some((min, max)) } else { None }
}
