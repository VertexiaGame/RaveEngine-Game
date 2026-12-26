use crate::common::game::assets::{
    components::Mesh as MeshComponent, meshes::PreserveMeshTransform,
};
use crate::common::game::bricks::components::BrickPhysics;
use bevy::prelude::*;
use std::collections::HashMap;
#[derive(Resource, Default)]
pub struct PlayInClientProcesses {
    pub client_process: Option<std::process::Child>,
}
#[derive(Resource, Default)]
pub struct PlaytestBackup {
    pub tools: Vec<crate::common::game::bricks::data::BrickData>,
    pub bricks: Vec<(Entity, crate::common::game::bricks::data::BrickData)>,
    pub scripts: Vec<crate::common::core::vrtx::VrtxScript>,
    pub images: Vec<crate::common::core::vrtx::VrtxImage>,
    pub meshes: Vec<PlaytestMesh>,
    pub textures: Vec<crate::common::core::vrtx::VrtxTexture>,
    pub sounds: Vec<crate::common::core::vrtx::VrtxSound>,
    pub gravity: Option<Vec3>,
    pub players_service: Option<crate::studio::tools::PlayersService>,
}

pub struct PlaytestMesh {
    pub entity: Entity,
    pub parent: Option<Entity>,
    pub data: crate::common::core::vrtx::VrtxMesh,
}

impl PlaytestBackup {
    pub fn restore_geometry(
        &mut self,
        commands: &mut Commands,
        named: &mut HashMap<String, Entity>,
    ) {
        let mut brick_entities = Vec::with_capacity(self.bricks.len());
        let mut restored = HashMap::with_capacity(self.meshes.len() + self.bricks.len());
        let mut parents = Vec::new();
        for (original, mut data) in self.bricks.drain(..) {
            let parent = data.parent.take();
            let world_pose = data.global_transform.map(|pose| pose.compute_transform());
            let entity = crate::common::game::bricks::data::spawn_from_data_with_children(
                commands,
                &data,
                |old, new| {
                    restored.insert(old, new);
                },
            );
            brick_entities.push(entity);
            restored.insert(original, entity);
            named.insert(data.name, entity);
            if let Some(parent) = parent {
                parents.push((entity, parent, None, world_pose));
            }
        }
        for mut tool in self.tools.drain(..) {
            let parent = tool.parent.take();
            let world_pose = tool.global_transform.map(|pose| pose.compute_transform());
            let entity = crate::common::game::bricks::data::spawn_from_data_with_children(
                commands,
                &tool,
                |old, new| {
                    restored.insert(old, new);
                },
            );
            if let Some(parent) = parent {
                parents.push((entity, parent, None, world_pose));
            }
        }
        let mut mesh_names = Vec::new();
        for PlaytestMesh {
            entity: original,
            parent,
            data: mesh,
        } in self.meshes.drain(..)
        {
            let asset = MeshComponent {
                asset_id: mesh.asset_id,
                normalize: mesh.normalize,
            };
            let entity = commands
                .spawn((
                    mesh.transform,
                    Name::new(mesh.name.clone()),
                    asset,
                    PreserveMeshTransform(asset),
                    BrickPhysics {
                        enabled: mesh.physics_enabled,
                        bounciness: mesh.bounciness,
                        player_can_collide: mesh.player_can_collide,
                        friction: mesh.friction,
                        gravity_scale: mesh.gravity_scale,
                        mass: mesh.mass,
                    },
                    avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
                    Pickable::default(),
                    Visibility::Visible,
                ))
                .id();
            restored.insert(original, entity);
            if let Some(parent) = parent {
                let named_parent = mesh
                    .parent_name
                    .as_ref()
                    .and_then(|name| named.get(name))
                    .copied();
                parents.push((entity, parent, named_parent, None));
            }
            crate::common::core::vrtx::VrtxDetector::spawn_all(&mesh.detectors, commands, entity, false);
            mesh_names.push((mesh.name, entity));
        }
        named.extend(mesh_names);
        for (entity, original_parent, named_parent, world_pose) in parents {
            let parent = restored
                .get(&original_parent)
                .copied()
                .or(named_parent)
                .unwrap_or(original_parent);
            commands.queue(move |world: &mut World| {
                let valid_parent = parent != entity && world.get_entity(parent).is_ok();
                if let Ok(mut child) = world.get_entity_mut(entity) {
                    if valid_parent {
                        child.insert(ChildOf(parent));
                    } else if let Some(pose) = world_pose {
                        child.insert(pose);
                    }
                }
            });
        }
        for image_data in self.images.drain(..) {
            let parent = image_data.resolve_parent(&brick_entities, named);
            let face = image_data
                .face
                .as_deref()
                .and_then(crate::common::game::assets::components::ImageFace::from_str);
            let cmd = commands.spawn((
                image_data.transform,
                Name::new(image_data.name),
                crate::common::game::assets::components::Image {
                    asset_id: image_data.asset_id,
                    face,
                },
                Pickable::default(),
                Visibility::Visible,
            ));
            let new_image_entity = cmd.id();
            if let Some(parent) = parent {
                commands.entity(parent).add_child(new_image_entity);
            }
        }
    }
}
#[derive(Component)]
pub struct InEditorPlaytestClient;

pub(crate) fn start_playtest_client_scripts(
    _: On<Add, InEditorPlaytestClient>,
    mut commands: Commands,
) {
    commands.insert_resource(crate::scripting::vm::client_vm::ClientScriptVM::new());
}

pub(crate) fn stop_playtest_client_scripts(
    _: On<Remove, InEditorPlaytestClient>,
    mut commands: Commands,
) {
    commands.remove_resource::<crate::scripting::vm::client_vm::ClientScriptVM>();
}
#[derive(Resource, Default)]
pub struct ActiveScriptEditor {
    pub entity: Option<Entity>,
    pub open: bool,
    pub buffer: String,
    pub error: Option<String>,
    pub open_entities: Vec<Entity>,
}
pub fn cleanup_play_processes_on_exit(
    events: MessageReader<AppExit>,
    mut play_processes: ResMut<PlayInClientProcesses>,
) {
    if !events.is_empty() {
        crate::app::server::bootstrap::request_playtest_server_shutdown();
        if let Some(mut child) = play_processes.client_process.take() {
            let _ = child.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::core::vrtx::VrtxMesh;
    use crate::common::game::assets::{MeshAssetCache, MeshAssetMeta, meshes::apply_cached_meshes};

    #[test]
    fn restores_brick_parents_after_old_entities_are_despawned() {
        use crate::common::game::bricks::data::BrickData;
        let mut world = World::new();
        let old_parent = world.spawn_empty().id();
        let old_child = world.spawn(ChildOf(old_parent)).id();
        let missing_parent = world.spawn_empty().id();
        let orphan = world.spawn_empty().id();
        let mut backup = PlaytestBackup {
            bricks: vec![
                (old_child, BrickData::object("Child", Some(old_parent))),
                (old_parent, BrickData::object("Parent", None)),
                (orphan, BrickData::object("Orphan", Some(missing_parent))),
            ],
            ..default()
        };
        let mut named = HashMap::new();
        let mut commands = world.commands();
        commands.entity(old_parent).despawn();
        commands.entity(missing_parent).despawn();
        backup.restore_geometry(&mut commands, &mut named);
        world.flush();
        assert_eq!(
            world.get::<ChildOf>(named["Child"]).unwrap().parent(),
            named["Parent"]
        );
        assert!(world.get::<ChildOf>(named["Orphan"]).is_none());
    }

    #[test]
    fn restores_decals_to_their_original_same_named_parts() {
        use crate::common::core::vrtx::VrtxImage;
        use crate::common::game::assets::components::Image;
        use crate::common::game::bricks::data::BrickData;

        let mut world = World::new();
        let mut backup = PlaytestBackup::default();
        for index in 0..3 {
            let original = world.spawn_empty().id();
            world.despawn(original);
            let mut part = BrickData::object("SpawnLocation", None);
            part.transform = Transform::from_xyz(index as f32, 0.0, 0.0);
            backup.bricks.push((original, part));
            backup.images.push(VrtxImage {
                name: "Decal".into(),
                asset_id: index + 10,
                face: Some("top".into()),
                parent_name: Some("SpawnLocation".into()),
                parent_brick_index: Some(index),
                transform: Transform::IDENTITY,
            });
        }

        backup.restore_geometry(&mut world.commands(), &mut HashMap::new());
        world.flush();

        let mut decals = world.query::<(&Image, &ChildOf)>();
        assert_eq!(decals.iter(&world).count(), 3);
        for (image, parent) in decals.iter(&world) {
            let transform = world.get::<Transform>(parent.parent()).unwrap();
            assert_eq!(transform.translation.x, (image.asset_id - 10) as f32);
        }
    }

    #[test]
    fn restores_mesh_transforms_and_parentage_with_duplicate_names() {
        let mut app = App::new();
        let mut cache = MeshAssetCache::default();
        cache.meta.insert(
            38,
            MeshAssetMeta {
                size_studs: Vec3::ONE,
                normalized_size_studs: Vec3::ONE,
                rotation: Quat::from_rotation_x(1.0),
            },
        );
        app.insert_resource(cache)
            .add_systems(Update, apply_cached_meshes);
        let world = app.world_mut();
        let parent = world.spawn_empty().id();
        let child = world.spawn_empty().id();
        let parent_pose = Transform::from_xyz(10.0, 8.0, 6.0);
        let child_pose = Transform::from_xyz(1.0, 2.0, 3.0);
        let snapshot = |entity, parent: Option<Entity>, transform| PlaytestMesh {
            entity,
            parent,
            data: VrtxMesh {
                detectors: Vec::new(),
                name: "Mesh".into(),
                asset_id: 38,
                normalize: true,
                parent_name: parent.map(|_| "Mesh".into()),
                transform,
                physics_enabled: true,
                bounciness: 0.3,
                player_can_collide: true,
                friction: 0.3,
                gravity_scale: 1.0,
                mass: 1.0,
            },
        };
        let mut backup = PlaytestBackup {
            meshes: vec![
                snapshot(child, Some(parent), child_pose),
                snapshot(parent, None, parent_pose),
            ],
            ..default()
        };
        let mut commands = world.commands();
        backup.restore_geometry(&mut commands, &mut HashMap::new());
        world.flush();

        app.update();
        let world = app.world_mut();
        let (transform, parent, physics) = world
            .query::<(&Transform, &ChildOf, &BrickPhysics)>()
            .single(world)
            .unwrap();
        assert_eq!(*transform, child_pose);
        assert_eq!(
            *world.get::<Transform>(parent.parent()).unwrap(),
            parent_pose
        );
        assert!(physics.enabled);
    }
}
