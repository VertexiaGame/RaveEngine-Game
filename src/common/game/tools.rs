use super::assets::{components::Mesh as MeshAsset, meshes::PreserveMeshTransform};
use super::bricks::components::{
    Brick, BrickColor, BrickMaterial, BrickPhysics, BrickShape, BrickShapeComponent, BrickStuds,
};
use super::bricks::data::{BrickData, spawn_from_data};
use crate::common::core::vrtx::{VrtxBrick, VrtxDetector, VrtxMesh, VrtxTool};
use crate::common::net::components::NetworkTransform;
use bevy::prelude::*;
use lightyear::prelude::{DisableReplicateHierarchy, Replicate};
use serde::{Deserialize, Serialize};

#[derive(Component, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[require(Transform, Visibility)]
pub struct Tool {
    pub disable_step_pickup: bool,
    pub enabled: bool,
    #[serde(with = "crate::common::core::vrtx::types::transform_serde")]
    pub grip: Transform,
}

impl Default for Tool {
    fn default() -> Self {
        Self {
            disable_step_pickup: false,
            enabled: true,
            grip: Transform::IDENTITY,
        }
    }
}

pub const HANDLE_NAME: &str = "Handle";

#[derive(Component, Default, Serialize, Deserialize)]
#[require(Transform, Visibility)]
pub struct StarterPack;

#[derive(Component, Default, Serialize, Deserialize)]
pub struct Backpack;

impl StarterPack {
    pub(crate) fn spawn<'a>(commands: &'a mut Commands) -> bevy::ecs::system::EntityCommands<'a> {
        commands.spawn((Name::new("StarterPack"), Self))
    }
}

pub(crate) fn find_handle(world: &World, tool: Entity) -> Option<(Entity, Transform)> {
    let mut handles = world.get::<Children>(tool)?.iter().filter_map(|entity| {
        (world.get::<Name>(entity)?.as_str() == HANDLE_NAME
            && (world
                .get::<super::bricks::components::Brick>(entity)
                .is_some()
                || world.get::<MeshAsset>(entity).is_some()))
        .then(|| {
            world
                .get::<Transform>(entity)
                .copied()
                .map(|pose| (entity, pose))
        })
        .flatten()
    });
    let handle = handles.next()?;
    handles.next().is_none().then_some(handle)
}

#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EquippedTool {
    pub id: i32,
    pub generation: u32,
    pub model: Option<VrtxTool>,
}

pub(crate) enum ToolModel {
    Studio,
    Template,
    World,
    Held,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct WorldToolPlacement(Transform);

#[cfg(test)]
pub(crate) fn new_tool(transform: Transform, starter_pack: bool) -> VrtxTool {
    VrtxTool {
        name: "Tool".into(),
        transform,
        starter_pack,
        settings: Tool::default(),
        scripts: Vec::new(),
        bricks: vec![VrtxBrick {
            detectors: Vec::new(),
            name: HANDLE_NAME.into(),
            transform: Transform::IDENTITY.with_scale(Vec3::new(0.55, 1.5, 0.55)),
            shape: BrickShape::Block,
            color: Color::srgb(0.30, 0.52, 0.66),
            material: Default::default(),
            spawn_location: None,
            physics_enabled: false,
            player_can_collide: true,
            bounciness: 0.3,
            friction: 0.3,
            gravity_scale: 1.0,
            mass: 1.0,
            show_studs: false,
            disable_bevel: false,
        }],
        meshes: Vec::new(),
    }
}

pub(crate) fn inverse_pose(pose: Transform) -> Transform {
    let rotation = pose.rotation.inverse();
    Transform::from_translation(rotation * -pose.translation).with_rotation(rotation)
}

pub(crate) fn spawn_tool_model(
    commands: &mut Commands,
    tool: &VrtxTool,
    mode: ToolModel,
    parent: Option<(Entity, Transform)>,
) -> (Entity, Vec<Entity>) {
    let (parent, transform) = parent.map_or((None, tool.transform), |(entity, transform)| {
        (Some(entity), transform)
    });
    let root_transform = if matches!(mode, ToolModel::World) {
        Transform::IDENTITY
    } else {
        transform
    };
    let mut root = commands.spawn((
        Name::new(tool.name.clone()),
        root_transform,
        Visibility::Inherited,
    ));
    if !matches!(mode, ToolModel::Held) {
        root.insert(tool.settings);
    }
    if let Some(parent) = parent {
        root.insert(ChildOf(parent));
    }
    if matches!(mode, ToolModel::World | ToolModel::Template) {
        root.insert((network_pose(root_transform), DisableReplicateHierarchy));
    }
    if matches!(mode, ToolModel::World) {
        root.insert((Replicate::default(), WorldToolPlacement(transform)));
    }
    let root = root.id();
    let mut parts = Vec::new();
    let mut spawn = |mut data: BrickData| {
        data.parent = Some(root);
        match mode {
            ToolModel::World => {
                data.transform = transform.mul_transform(data.transform);
            }
            ToolModel::Studio | ToolModel::Template | ToolModel::Held => {}
        }
        if matches!(mode, ToolModel::World) {
            data.physics = Some(BrickPhysics {
                enabled: false,
                player_can_collide: data.physics.is_some_and(|p| p.player_can_collide),
                ..data.physics.unwrap_or_default()
            });
        }
        let entity = spawn_from_data(commands, &data);
        let mut part = commands.entity(entity);
        if let Some(mesh) = data.mesh_asset {
            part.insert(PreserveMeshTransform(mesh));
        }
        match mode {
            ToolModel::World => {
                part.insert((network_pose(data.transform), Replicate::default()));
            }
            ToolModel::Template => {
                part.insert(network_pose(data.transform));
            }
            ToolModel::Held => {
                part.remove::<BrickPhysics>().insert(Pickable::IGNORE);
            }
            ToolModel::Studio => {}
        }
        parts.push(entity);
    };
    for data in tool_parts(tool) {
        spawn(data);
    }
    if !matches!(mode, ToolModel::Held) {
        for script in &tool.scripts {
            spawn_from_data(
                commands,
                &BrickData {
                    server_script: Some(script.clone()),
                    ..BrickData::object(&script.name, Some(root))
                },
            );
        }
    }
    (root, parts)
}

fn network_pose(pose: Transform) -> NetworkTransform {
    NetworkTransform {
        translation: pose.translation,
        rotation: pose.rotation,
        scale: pose.scale,
        ..default()
    }
}

pub(crate) fn tool_parts(tool: &VrtxTool) -> impl Iterator<Item = BrickData> {
    tool.bricks
        .iter()
        .map(|brick| BrickData {
            detectors: brick.detectors.clone(),
            transform: brick.transform,
            is_brick: true,
            shape: brick.shape,
            disable_bevel: brick.disable_bevel,
            color: Some(brick.color),
            material: brick.material,
            studs: brick.show_studs,
            physics: Some(BrickPhysics {
                enabled: brick.physics_enabled,
                bounciness: brick.bounciness,
                player_can_collide: brick.player_can_collide,
                friction: brick.friction,
                gravity_scale: brick.gravity_scale,
                mass: brick.mass,
            }),
            ..BrickData::object(&brick.name, None)
        })
        .chain(tool.meshes.iter().map(|mesh| BrickData {
            detectors: mesh.detectors.clone(),
            transform: mesh.transform,
            mesh_asset: Some(MeshAsset {
                asset_id: mesh.asset_id,
                normalize: mesh.normalize,
            }),
            physics: Some(BrickPhysics {
                enabled: mesh.physics_enabled,
                bounciness: mesh.bounciness,
                player_can_collide: mesh.player_can_collide,
                friction: mesh.friction,
                gravity_scale: mesh.gravity_scale,
                mass: mesh.mass,
            }),
            ..BrickData::object(&mesh.name, None)
        }))
}

pub(crate) fn record_tool_part(
    tool: &mut VrtxTool,
    name: &Name,
    transform: Transform,
    shape: Option<&BrickShapeComponent>,
    is_brick: bool,
    mesh: Option<&MeshAsset>,
    physics: Option<&BrickPhysics>,
    color: Color,
    material: BrickMaterial,
    show_studs: bool,
    detectors: Vec<VrtxDetector>,
) {
    let physics = physics.copied().unwrap_or_default();
    if is_brick {
        tool.bricks.push(VrtxBrick {
            detectors: detectors,
            name: name.to_string(),
            transform,
            shape: shape.map_or(BrickShape::Block, |shape| shape.shape),
            color,
            material,
            show_studs,
            disable_bevel: shape.is_some_and(|shape| shape.disable_bevel),
            spawn_location: None,
            physics_enabled: physics.enabled,
            bounciness: physics.bounciness,
            player_can_collide: physics.player_can_collide,
            friction: physics.friction,
            gravity_scale: physics.gravity_scale,
            mass: physics.mass,
        });
    } else if let Some(mesh) = mesh {
        tool.meshes.push(VrtxMesh {
            detectors: detectors,
            name: name.to_string(),
            asset_id: mesh.asset_id,
            normalize: mesh.normalize,
            transform,
            parent_name: None,
            physics_enabled: physics.enabled,
            bounciness: physics.bounciness,
            player_can_collide: physics.player_can_collide,
            friction: physics.friction,
            gravity_scale: physics.gravity_scale,
            mass: physics.mass,
        });
    }
}

pub(crate) fn client_tool_script(
    name: &Name,
    local: Option<&crate::scripting::ecs::LocalScript>,
    module: Option<&crate::scripting::ecs::ModuleScript>,
) -> Option<crate::common::core::vrtx::VrtxScript> {
    let (script_type, code, enabled) = match (local, module) {
        (Some(script), _) => (1, &script.code, script.enabled),
        (_, Some(script)) => (2, &script.code, true),
        _ => return None,
    };
    Some(crate::common::core::vrtx::VrtxScript {
        name: name.to_string(), script_type, code: code.clone(), parent_name: None, enabled,
    })
}

pub(crate) fn capture_held_tool(world: &World, root: Entity) -> Option<VrtxTool> {
    let mut tool = VrtxTool {
        name: world.get::<Name>(root)?.to_string(),
        transform: Transform::IDENTITY,
        settings: *world.get::<Tool>(root)?,
        starter_pack: false,
        scripts: Vec::new(),
        bricks: Vec::new(),
        meshes: Vec::new(),
    };
    tool.scripts.extend(
        world.get::<Children>(root).into_iter().flat_map(Children::iter).filter_map(|child| {
            client_tool_script(
                world.get::<Name>(child)?,
                world.get::<crate::scripting::ecs::LocalScript>(child),
                world.get::<crate::scripting::ecs::ModuleScript>(child),
            )
        })
    );
    let pose = world.get::<WorldToolPlacement>(root).map_or_else(
        || {
            Transform::from_scale(
                world
                    .get::<Transform>(root)
                    .map_or(Vec3::ONE, |pose| pose.scale),
            )
        },
        |placement| inverse_pose(placement.0),
    );
    let mut pending = vec![(root, tool.settings.grip.mul_transform(pose))];
    while let Some((parent, pose)) = pending.pop() {
        for child in world
            .get::<Children>(parent)
            .into_iter()
            .flat_map(Children::iter)
        {
            let pose =
                pose.mul_transform(world.get::<Transform>(child).copied().unwrap_or_default());
            if let Some(name) = world.get::<Name>(child) {
                record_tool_part(
                    &mut tool,
                    name,
                    pose,
                    world.get::<BrickShapeComponent>(child),
                    world.get::<Brick>(child).is_some(),
                    world.get::<MeshAsset>(child),
                    world.get::<BrickPhysics>(child),
                    world
                        .get::<BrickColor>(child)
                        .copied()
                        .unwrap_or_default()
                        .color,
                    world
                        .get::<BrickMaterial>(child)
                        .copied()
                        .unwrap_or_default(),
                    world
                        .get::<BrickStuds>(child)
                        .is_none_or(|studs| studs.enabled),
                    VrtxDetector::snapshot(world.get::<Children>(child), |detector| {
                        Some((world.get::<Name>(detector)?, world.get::<super::detectors::ClickDetector>(detector)?))
                    }),
                );
            }
            pending.push((child, pose));
        }
    }
    Some(tool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equipped_geometry_keeps_the_authored_pose_from_starter_pack_and_workspace() {
        let mut world = World::new();
        let arm = world.spawn(Transform::IDENTITY).id();
        let placement = Transform::from_xyz(12.0, 3.0, -7.0)
            .with_rotation(Quat::from_rotation_y(0.7))
            .with_scale(Vec3::splat(1.5));
        let mut tool = new_tool(placement, false);
        let handle = &mut tool.bricks[0];
        handle.transform.translation = Vec3::Y;
        handle.transform.rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let mut tip = handle.clone();
        tip.name = "Tip".into();
        tip.transform.translation += Vec3::X;
        tool.bricks.push(tip);

        for mode in [ToolModel::Template, ToolModel::World] {
            let (source, _) = spawn_tool_model(&mut world.commands(), &tool, mode, None);
            world.flush();
            let held = capture_held_tool(&world, source).unwrap();
            let (root, geometry) = spawn_tool_model(
                &mut world.commands(),
                &held,
                ToolModel::Held,
                Some((arm, Transform::from_xyz(0.1, 0.2, 0.3))),
            );
            world.flush();
            assert_eq!(world.get::<ChildOf>(root).unwrap().parent(), arm);
            for (entity, brick) in geometry.into_iter().zip(&tool.bricks) {
                let expected =
                    Transform::from_scale(placement.scale).mul_transform(brick.transform);
                let pose = world.get::<Transform>(entity).unwrap();
                assert!(pose.translation.abs_diff_eq(expected.translation, 1e-5));
                assert!(pose.rotation.abs_diff_eq(expected.rotation, 1e-5));
                assert!(pose.scale.abs_diff_eq(expected.scale, 1e-5));
                assert!(world.get::<BrickPhysics>(entity).is_none());
            }
        }
    }
}
