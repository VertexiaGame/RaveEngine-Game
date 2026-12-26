use super::core::{Instance, is_engine_owned};
use super::hierarchy::detach;
use crate::common::game::assets::components::{Image, Mesh, Sound, Texture, TexturePixels};
use crate::common::game::assets::meshes::PreserveMeshTransform;
use crate::common::game::bricks::components::{
    Brick, BrickColor, BrickMaterial, BrickPhysics, BrickShapeComponent, BrickStuds, SpawnLocation,
};
use crate::common::game::tools::{Tool, WorldToolPlacement};
use crate::common::game::detectors::{ClickDetector, Folder, Model};
use crate::common::net::components::NetworkTransform;
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
use crate::scripting::plugin::player_life::ForceField;
use crate::scripting::vm::sandbox::{MAX_ENTITY_SPAWNS_PER_TICK, try_spawn_entities};
use avian3d::prelude::CollisionLayers;
use bevy::ecs::entity::EntityCloner;
use bevy::prelude::*;
use lightyear::prelude::Replicate;
use mlua::prelude::*;

pub(super) fn clone_instance(lua: &Lua, world: &mut World, root: Entity) -> LuaResult<LuaValue> {
    if world.get_entity(root).is_err() {
        return Err(LuaError::runtime("Instance to clone has been destroyed"));
    }
    if is_engine_owned(world, root) {
        return Ok(LuaValue::Nil);
    }

    let originals = instance_tree(world, root, MAX_ENTITY_SPAWNS_PER_TICK as usize)
        .ok_or_else(|| LuaError::runtime("entity spawn limit exceeded for this tick"))?;
    try_spawn_entities(lua, originals.len() as u32)?;

    let clone_root = clone_tree(world, &originals);
    match lua.create_userdata(Instance { entity: clone_root }) {
        Ok(handle) => Ok(LuaValue::UserData(handle)),
        Err(error) => { world.despawn(clone_root); Err(error) }
    }
}

pub(crate) fn instance_tree(world: &World, root: Entity, limit: usize) -> Option<Vec<(Entity, Option<usize>)>> {
    let mut originals = vec![(root, None)];
    let mut index = 0;
    while let Some(&(parent, _)) = originals.get(index) {
        if let Some(children) = world.get::<Children>(parent) {
            for child in children.iter() {
                if is_engine_owned(world, child) {
                    continue;
                }
                if originals.len() >= limit {
                    return None;
                }
                originals.push((child, Some(index)));
            }
        }
        index += 1;
    }
    Some(originals)
}

pub(crate) fn clone_tree(world: &mut World, originals: &[(Entity, Option<usize>)]) -> Entity {
    use crate::scripting::ecs::RemoteEvent;
    let mut builder = EntityCloner::build_opt_in(world);
    builder.without_required_components(|builder| {
        builder
            .allow::<(Name, Transform, Image, Mesh, Texture, TexturePixels, Sound, RemoteEvent)>()
            .allow::<(
                Brick,
                BrickColor,
                BrickMaterial,
                BrickPhysics,
                BrickShapeComponent,
                BrickStuds,
                SpawnLocation,
                CollisionLayers,
            )>()
            .allow::<(ForceField, ModuleScript, Tool, WorldToolPlacement, ClickDetector, Folder, Model)>();
    });
    let mut cloner = builder.finish();

    let clone_root = world.spawn_empty().id();
    let mut copies = Vec::with_capacity(originals.len());
    for &(original, parent) in originals {
        let clone = parent.map_or(clone_root, |_| world.spawn_empty().id());
        cloner.clone_entity(world, original, clone);
        finish_clone(world, original, clone);
        if let Some(parent) = parent {
            world.entity_mut(clone).insert(ChildOf(copies[parent]));
        }
        copies.push(clone);
    }
    clone_root
}

fn finish_clone(world: &mut World, original: Entity, clone: Entity) {
    let server = world
        .get::<ServerScript>(original)
        .map(|script| ServerScript {
            code: script.code.clone(),
            enabled: script.enabled,
            ..default()
        });
    let local = world
        .get::<LocalScript>(original)
        .map(|script| LocalScript {
            code: script.code.clone(),
            enabled: script.enabled,
            ..default()
        });
    let mesh = world.get::<Mesh>(clone).copied();
    let is_brick = world.get::<Brick>(clone).is_some();
    let should_replicate = world.get::<SpawnLocation>(clone).is_none()
        && (is_brick
            || mesh.is_some()
            || world.get::<Image>(clone).is_some()
            || world.get::<Texture>(clone).is_some()
            || world.get::<Sound>(clone).is_some()
            || world.get::<crate::scripting::ecs::RemoteEvent>(clone).is_some()
            || world.get::<ClickDetector>(clone).is_some()
            || world.get::<Folder>(clone).is_some()
            || world.get::<Model>(clone).is_some()
            || world.get::<Tool>(clone).is_some());
    let mut instance = world.entity_mut(clone);
    if instance.contains::<Tool>() {
        instance.insert(lightyear::prelude::DisableReplicateHierarchy);
    }
    if server.is_some() || local.is_some() || instance.contains::<ModuleScript>() {
        instance.remove::<(Transform, GlobalTransform)>();
    } else {
        instance.insert_if_new(Transform::default());
    }
    if let Some(script) = server {
        instance.insert(script);
    }
    if let Some(script) = local {
        instance.insert(script);
    }
    if let Some(mut sound) = instance.get_mut::<Sound>() {
        sound.playing = false;
        sound.position = 0.0;
    }
    if let Some(mesh) = mesh {
        instance.insert_if_new(BrickPhysics::default());
        instance.insert(PreserveMeshTransform(mesh));
    }
    if (is_brick || mesh.is_some() || instance.contains::<Tool>() || instance.contains::<Model>())
        && let Some(&transform) = instance.get::<Transform>()
    {
        instance.insert(NetworkTransform {
            translation: transform.translation,
            rotation: transform.rotation,
            scale: transform.scale,
            ..default()
        });
    }
    detach(instance, should_replicate.then(Replicate::default));
}
