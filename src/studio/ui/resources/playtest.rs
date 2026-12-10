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
    pub bricks: Vec<crate::common::game::bricks::data::BrickData>,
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
    pub fn restore_meshes(&mut self, commands: &mut Commands, named: &mut HashMap<String, Entity>) {
        let mut restored = HashMap::with_capacity(self.meshes.len());
        let mut parents = Vec::new();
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
                parents.push((entity, parent, named_parent));
            }
            mesh_names.push((mesh.name, entity));
        }
        named.extend(mesh_names);
        for (entity, parent, named_parent) in parents {
            if let Some(parent) = restored.get(&parent).copied().or(named_parent)
                && parent != entity
            {
                commands.entity(parent).add_child(entity);
            }
        }
    }
}
#[derive(Component)]
pub struct InEditorPlaytestClient;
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
        backup.restore_meshes(&mut commands, &mut HashMap::new());
        world.flush();

        app.update();
        let world = app.world_mut();
        let (transform, parent, physics) = world
            .query::<(&Transform, &ChildOf, &BrickPhysics)>()
            .single(world)
            .unwrap();
        assert_eq!(*transform, child_pose);
        assert_eq!(*world.get::<Transform>(parent.parent()).unwrap(), parent_pose);
        assert!(physics.enabled);
    }
}
