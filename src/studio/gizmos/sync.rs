use super::assets::{configuration_changed, ensure_gizmo_assets};
use super::components::{GizmoAssets, GizmoConfiguration, ToolBounds, ToolGizmo};
use crate::common::game::assets::components::{Image, Mesh as MeshAsset, Sound};
use crate::common::game::bricks::components::{Brick, BrickShapeComponent};
use crate::common::game::tools::Tool;
use crate::studio::tools::{DragState, HoverState, Selection, ToolState};
use bevy::camera::primitives::Aabb;
use bevy::picking::mesh_picking::ray_cast::SimplifiedMesh;
use bevy::prelude::*;
pub(crate) fn update_gizmos(
    mut commands: Commands,
    selection: Res<Selection>,
    tool_state: Res<State<ToolState>>,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    gizmos: Query<Entity, With<ToolGizmo>>,
    image_children: Query<Option<&ChildOf>, With<Image>>,
    bricks: Query<(), With<Brick>>,
    targets: Query<
        (),
        (With<Transform>, Or<(With<Brick>, With<Tool>, With<Image>, With<MeshAsset>, With<Sound>)>),
    >,
    tools: Query<(), With<Tool>>,
    parents: Query<&ChildOf>,
    sounds: Query<&Sound>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut gizmo_assets: Local<Option<GizmoAssets>>,
    mut previous_configuration: Local<Option<GizmoConfiguration>>,
) {
    let playtesting_active = playtest.map_or(false, |p| p.active);
    let selected_entity = selection
        .entity
        .filter(|&entity| targets.contains(entity))
        .map(|entity| {
            parents.iter_ancestors(entity)
                .find(|parent| tools.contains(*parent) && selection.entities.contains(parent))
                .unwrap_or(entity)
        });
    let configuration = GizmoConfiguration {
        selected_entity,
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
    let Some(selected_entity) = selected_entity else {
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
                        tool_bounds: None,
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
                        tool_bounds: None,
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
                        tool_bounds: None,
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
    mut gizmos: Query<(Entity, &mut Transform, &mut GlobalTransform, &mut ToolGizmo)>,
    bricks: Query<
        (
            &GlobalTransform,
            Option<&BrickShapeComponent>,
        ),
        (With<Brick>, Without<ToolGizmo>),
    >,
    tools: Query<&GlobalTransform, (With<crate::common::game::tools::Tool>, Without<ToolGizmo>)>,
    children: Query<&Children>,
    images: Query<
        (&GlobalTransform, Option<&ChildOf>),
        (
            With<crate::common::game::assets::components::Image>,
            Without<Brick>,
            Without<ToolGizmo>,
        ),
    >,
    meshes: Query<
        (&GlobalTransform, Option<&Aabb>),
        (
            With<crate::common::game::assets::components::Mesh>,
            Without<Brick>,
            Without<crate::common::game::assets::components::Image>,
            Without<ToolGizmo>,
        ),
    >,
    sounds: Query<
        (&GlobalTransform, &crate::common::game::assets::components::Sound),
        (
            With<crate::common::game::assets::components::Sound>,
            Without<Brick>,
            Without<crate::common::game::assets::components::Image>,
            Without<crate::common::game::assets::components::Mesh>,
            Without<ToolGizmo>,
        ),
    >,
    camera_query: Query<&Transform, (With<bevy::camera_controller::free_camera::FreeCamera>, Without<ToolGizmo>)>,
    selection: Res<Selection>,
    hover_state: Res<HoverState>,
    drag_state: Res<DragState>,
) {
    let camera_pos = camera_query
        .iter()
        .next()
        .map(|t| t.translation)
        .unwrap_or(Vec3::ZERO);
    let group_bounds = (selection.entities.len() > 1)
        .then(|| selection_bounds(&selection.entities, &bricks))
        .flatten();
    let mut last_tool = None;
    for (entity, mut transform, mut global, mut gizmo) in &mut gizmos {
        let (center, face_offset, rotation) = if let Ok((brick_global, shape)) = bricks.get(gizmo.target) {
            let rotation = brick_global.rotation();
            let world_axis = rotation * gizmo.axis;
            let (center, face_offset) = match group_bounds {
                Some((min, max)) => {
                    let center = (min + max) * 0.5;
                    let offset = selection.entities.iter().filter_map(|&entity| {
                        let (global, shape) = bricks.get(entity).ok()?;
                        Some(world_axis.dot(global.translation() - center)
                            + projected_radius(global, brick_half_extents(shape), world_axis))
                    }).fold(0.0, f32::max);
                    (center, offset)
                }
                None => (brick_global.translation(),
                    projected_radius(brick_global, brick_half_extents(shape), world_axis)),
            };
            (center, face_offset, rotation)
        } else if let Ok(tool) = tools.get(gizmo.target) {
            let bounds = match last_tool {
                Some((target, bounds)) if target == gizmo.target => bounds,
                _ => {
                    let bounds = tool_bounds(tool, children.iter_descendants(gizmo.target).filter_map(|part| {
                        if let Ok((global, shape)) = bricks.get(part) {
                            return Some((global, Vec3::ZERO, brick_half_extents(shape)));
                        }
                        let (global, bounds) = meshes.get(part).ok()?;
                        let bounds = bounds?;
                        Some((global, Vec3::from(bounds.center), Vec3::from(bounds.half_extents)))
                    }));
                    last_tool = Some((gizmo.target, bounds));
                    bounds
                }
            };
            if gizmo.tool_bounds != Some(bounds) {
                gizmo.tool_bounds = Some(bounds);
            }
            (bounds.center, gizmo.axis.abs().dot(bounds.half_extents), tool.rotation())
        } else if let Ok((image_global, image_child_of)) = images.get(gizmo.target) {
            if image_child_of.is_some_and(|co| bricks.contains(co.parent())) {
                continue;
            }
            let rotation = image_global.rotation();
            (
                image_global.translation(),
                projected_radius(image_global, Vec3::splat(0.5), rotation * gizmo.axis),
                rotation,
            )
        } else if let Ok((mesh_global, bounds)) = meshes.get(gizmo.target) {
            let (center, half) = bounds.map_or((Vec3::ZERO, Vec3::splat(0.5)), |bounds| {
                (Vec3::from(bounds.center), Vec3::from(bounds.half_extents))
            });
            let rotation = mesh_global.rotation();
            (
                mesh_global.transform_point(center),
                projected_radius(mesh_global, half, rotation * gizmo.axis),
                rotation,
            )
        } else if let Ok((sound_global, sound)) = sounds.get(gizmo.target) {
            if !sound.spatial {
                continue;
            }
            let rotation = sound_global.rotation();
            let icon_half = projected_radius(
                sound_global,
                Vec3::splat(0.5 * crate::studio::sound_icons::SOUND_ICON_SCALE),
                rotation * gizmo.axis,
            );
            let face_offset = if gizmo.tool == ToolState::Size {
                let radius = crate::studio::sound_icons::spatial_range_radius(
                    sound,
                    sound_global.scale(),
                );
                if radius > 0.5 {
                    radius
                } else {
                    icon_half
                }
            } else {
                icon_half
            };
            (sound_global.translation(), face_offset, rotation)
        } else {
            continue;
        };
        let center = match drag_state.group_rotation {
            Some(group) if drag_state.active && gizmo.tool == ToolState::Rotate => group.pivot,
            _ => center,
        };
        place_gizmo(
            &mut transform,
            &gizmo,
            center,
            face_offset,
            rotation,
            camera_pos,
            entity,
            &hover_state,
            &drag_state,
        );
        global.set_if_neq(GlobalTransform::from(*transform));
    }
}

fn tool_bounds<'a>(
    tool: &GlobalTransform,
    geometry: impl Iterator<Item = (&'a GlobalTransform, Vec3, Vec3)>,
) -> ToolBounds {
    let rotation = tool.rotation();
    let origin = tool.translation();
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for (global, center, half) in geometry {
        let center = rotation.inverse() * (global.transform_point(center) - origin);
        let radius = Vec3::new(
            projected_radius(global, half, rotation * Vec3::X),
            projected_radius(global, half, rotation * Vec3::Y),
            projected_radius(global, half, rotation * Vec3::Z),
        );
        min = min.min(center - radius);
        max = max.max(center + radius);
    }
    if min.is_finite() && max.is_finite() {
        ToolBounds {
            center: origin + rotation * ((min + max) * 0.5),
            half_extents: (max - min) * 0.5,
        }
    } else {
        ToolBounds {
            center: origin,
            half_extents: Vec3::splat(0.3),
        }
    }
}
fn place_gizmo(
    transform: &mut Transform,
    gizmo: &ToolGizmo,
    group_center: Vec3,
    face_offset: f32,
    global_rotation: Quat,
    camera_pos: Vec3,
    entity: Entity,
    hover_state: &HoverState,
    drag_state: &DragState,
) {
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
fn projected_radius(global: &GlobalTransform, half_extents: Vec3, axis: Vec3) -> f32 {
    let local_projection = global.affine().matrix3.transpose() * axis;
    local_projection.abs().dot(half_extents)
}

fn brick_half_extents(shape: Option<&BrickShapeComponent>) -> Vec3 {
    shape.map(|shape| shape.shape).unwrap_or_default().base_half_extents_world()
}
pub(crate) fn selection_bounds<F: bevy::ecs::query::QueryFilter>(
    entities: &[Entity],
    bricks: &Query<
        (
            &GlobalTransform,
            Option<&BrickShapeComponent>,
        ),
        F,
    >,
) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    let mut any = false;
    for &entity in entities {
        if let Ok((global, shape_opt)) = bricks.get(entity) {
            let pos = global.translation();
            let base_extents = brick_half_extents(shape_opt);
            let half = Vec3::new(
                projected_radius(global, base_extents, Vec3::X),
                projected_radius(global, base_extents, Vec3::Y),
                projected_radius(global, base_extents, Vec3::Z),
            );
            min = min.min(pos - half);
            max = max.max(pos + half);
            any = true;
        }
    }
    if any { Some((min, max)) } else { None }
}

#[cfg(test)]
#[test]
fn selecting_a_tool_script_clears_the_gizmos() {
    use crate::common::game::bricks::data::{BrickData, spawn_from_data};
    use crate::common::game::physics::PhysicsSimulationState;
    use crate::scripting::ecs::ServerScript;

    let mut app = App::new();
    app.init_resource::<Selection>()
        .insert_resource(State::new(ToolState::Move))
        .init_resource::<PhysicsSimulationState>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .add_systems(Update, update_gizmos);
    let world = app.world_mut();
    let tool = world.spawn(Tool::default()).id();
    let script = spawn_from_data(
        &mut world.commands(),
        &BrickData::tool_script(&Name::new("Script"), &ServerScript::default(), Some(tool)),
    );
    world.flush();
    assert_eq!(world.get::<ChildOf>(script).unwrap().parent(), tool);
    assert!(world.get::<Transform>(script).is_none());
    assert!(world.get::<Pickable>(script).is_none());

    world.resource_mut::<Selection>().replace_entities(vec![tool]);
    app.update();
    let world = app.world_mut();
    assert_eq!(world.query::<&ToolGizmo>().iter(world).count(), 6);

    world.entity_mut(script).insert(Transform::IDENTITY);
    let mut selection = world.resource_mut::<Selection>();
    selection.replace_entities(vec![script, tool]);
    app.update();
    let world = app.world_mut();
    assert_eq!(world.query::<&ToolGizmo>().iter(world).count(), 0);
}

#[cfg(test)]
#[test]
fn size_handles_follow_the_local_axes_of_a_rotated_cylinder() {
    use crate::common::game::bricks::components::BrickShape;

    let mut app = App::new();
    app.init_resource::<Selection>()
        .init_resource::<HoverState>()
        .init_resource::<DragState>()
        .add_systems(Update, sync_gizmos);
    let world = app.world_mut();
    let rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    let center = Vec3::new(4.0, 3.0, 2.0);
    let shape = BrickShape::Cylinder;
    let scale = Vec3::new(0.5, 250.0, 250.0);
    let target = world.spawn((
        Brick,
        BrickShapeComponent { shape, disable_bevel: false },
        GlobalTransform::from(Transform { translation: center, rotation, scale }),
    )).id();
    world.resource_mut::<Selection>().replace_entities(vec![target]);
    let handles = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z]
        .map(|axis| world.spawn((ToolGizmo { axis, tool: ToolState::Size, target, tool_bounds: None }, Transform::IDENTITY)).id());
    app.update();

    let gap = 0.6 * (center.length() / 17.32);
    for entity in handles {
        let world = app.world();
        let axis = world.get::<ToolGizmo>(entity).unwrap().axis;
        let half = axis.abs().dot(shape.base_half_extents_world() * scale);
        let expected = center + rotation * axis * (half + gap);
        assert!(world.get::<GlobalTransform>(entity).unwrap().translation().abs_diff_eq(expected, 1e-4));
    }
}

#[cfg(test)]
#[test]
fn tool_and_handle_gizmos_follow_an_offset_handle() {
    use crate::common::game::tools::Tool;
    use bevy::transform::TransformPlugin;

    let mut app = App::new();
    app.add_plugins(TransformPlugin)
        .init_resource::<Selection>()
        .init_resource::<HoverState>()
        .init_resource::<DragState>()
        .add_systems(
            PostUpdate,
            sync_gizmos.after(bevy::transform::TransformSystems::Propagate),
        );
    let world = app.world_mut();
    let root = world.spawn((Tool::default(), Transform::from_xyz(0.0, 0.14, 0.0))).id();
    let handle = world.spawn((Brick, Transform::from_xyz(1.4, 0.0, 0.0), ChildOf(root))).id();
    world.resource_mut::<Selection>().replace_entities(vec![root]);
    let arrow = world.spawn((ToolGizmo {
        axis: Vec3::X,
        tool: ToolState::Move,
        target: root,
        tool_bounds: None,
    }, Transform::IDENTITY)).id();
    let ring = world.spawn((ToolGizmo {
        axis: Vec3::Y,
        tool: ToolState::Rotate,
        target: root,
        tool_bounds: None,
    }, Transform::IDENTITY)).id();
    app.update();
    let center = Vec3::new(1.4, 0.14, 0.0);
    let expected_arrow = center + Vec3::X * (brick_half_extents(None).x + 0.6 * center.length() / 17.32);
    assert!(app.world().get::<GlobalTransform>(arrow).unwrap().translation().abs_diff_eq(expected_arrow, 1e-5));
    assert_eq!(app.world().get::<GlobalTransform>(ring).unwrap().translation(), center);

    let world = app.world_mut();
    world.resource_mut::<Selection>().replace_entities(vec![handle]);
    let mut ring_gizmo = world.get_mut::<ToolGizmo>(ring).unwrap();
    ring_gizmo.target = handle;
    ring_gizmo.tool_bounds = None;
    world.get_mut::<Transform>(handle).unwrap().translation = Vec3::Z;
    app.update();
    assert_eq!(app.world().get::<GlobalTransform>(ring).unwrap().translation(), Vec3::new(0.0, 0.14, 1.0));
    assert_eq!(app.world().get::<Transform>(root).unwrap().translation, Vec3::new(0.0, 0.14, 0.0));
}
