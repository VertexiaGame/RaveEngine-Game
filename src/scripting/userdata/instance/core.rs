use bevy::prelude::*;
use mlua::prelude::*;
use crate::common::game::bricks::components::Brick;
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Instance {
    pub entity: Entity,
}

pub(crate) fn to_studs(meters: f32) -> f32 {
    let studs = meters / 0.28;
    (studs * 10000.0).round() / 10000.0
}

pub fn class_name_of(world: &World, entity: Entity) -> &'static str {
    use crate::scripting::plugin::player_life::{CharacterModel, CharacterRootPart, ForceField, Humanoid};
    if world.get::<Humanoid>(entity).is_some() {
        return "Humanoid";
    }
    if world.get::<CharacterModel>(entity).is_some() {
        return "Model";
    }
    if world.get::<ForceField>(entity).is_some() {
        return "ForceField";
    }
    if world.get::<CharacterRootPart>(entity).is_some() {
        return "Part";
    }
    let name = world.get::<Name>(entity).map(|n| n.as_str()).unwrap_or("");
    if name == "Workspace" {
        return "Workspace";
    }
    if world
        .get::<crate::common::net::components::PlayersServiceContainer>(entity)
        .is_some()
    {
        return "Players";
    }
    if world
        .get::<crate::common::net::components::LightingServiceContainer>(entity)
        .is_some()
    {
        return "Lighting";
    }
    if world
        .get::<crate::common::net::components::AssetServiceContainer>(entity)
        .is_some()
    {
        return "AssetService";
    }
    if world
        .get::<crate::common::game::assets::components::Image>(entity)
        .is_some()
    {
        return "Image";
    }
    if world
        .get::<crate::common::game::assets::components::Texture>(entity)
        .is_some()
    {
        return "Texture";
    }
    if world
        .get::<crate::common::game::assets::components::Mesh>(entity)
        .is_some()
    {
        return "Mesh";
    }
    if world
        .get::<crate::common::game::assets::components::Sound>(entity)
        .is_some()
    {
        return "Sound";
    }
    if world
        .get::<crate::common::net::components::Player>(entity)
        .is_some()
    {
        return "Player";
    }
    if world.get::<crate::common::game::bricks::components::SpawnLocation>(entity).is_some() {
        return "SpawnLocation";
    }
    if world.get::<Brick>(entity).is_some() {
        return "Part";
    }
    if world.get::<ServerScript>(entity).is_some() {
        return "Script";
    }
    if world.get::<LocalScript>(entity).is_some() {
        return "LocalScript";
    }
    if world.get::<ModuleScript>(entity).is_some() {
        return "ModuleScript";
    }
    "Folder"
}

pub(crate) fn last_string_arg(args: &LuaMultiValue) -> Option<String> {
    args.iter().rev().find_map(|v| match v {
        LuaValue::String(s) => Some(s.to_string_lossy()),
        _ => None,
    })
}

pub(crate) fn last_boolean_arg(args: &LuaMultiValue) -> Option<bool> {
    args.iter().rev().find_map(|v| match v {
        LuaValue::Boolean(b) => Some(*b),
        _ => None,
    })
}

pub fn find_service_entity(world: &World, service_name: &str) -> Option<Entity> {
    if let Some(cache) = world.get_resource::<crate::scripting::vm::scheduler::ServiceEntities>() {
        let cached = match service_name {
            "Workspace" => cache.workspace,
            "Players" => cache.players,
            "Lighting" => cache.lighting,
            "AssetService" => cache.asset_service,
            _ => None,
        };
        if let Some(entity) = cached {
            if world
                .get::<Name>(entity)
                .is_some_and(|name| name.as_str() == service_name)
            {
                return Some(entity);
            }
        }
    }
    for archetype in world.archetypes().iter() {
        for location in archetype.entities() {
            let entity = location.id();
            if class_name_of(world, entity) == service_name {
                return Some(entity);
            }
        }
    }
    None
}

pub(crate) fn try_get_service(
    lua: &Lua,
    world: &mut World,
    key: &str,
) -> Option<LuaResult<LuaValue>> {
    match key {
        "Workspace" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(workspace_entity) = find_service_entity(world, "Workspace") {
                    lua.create_userdata(Instance {
                        entity: workspace_entity,
                    })
                    .map(LuaValue::UserData)
                } else {
                    Ok(LuaValue::Nil)
                }
            })(),
        ),
        "Players" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(players_entity) = find_service_entity(world, "Players") {
                    lua.create_userdata(Instance {
                        entity: players_entity,
                    })
                    .map(LuaValue::UserData)
                } else {
                    Ok(LuaValue::Nil)
                }
            })(),
        ),
        "Lighting" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(lighting_entity) = find_service_entity(world, "Lighting") {
                    lua.create_userdata(Instance {
                        entity: lighting_entity,
                    })
                    .map(LuaValue::UserData)
                } else {
                    Ok(LuaValue::Nil)
                }
            })(),
        ),
        "AssetService" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(asset_entity) = find_service_entity(world, "AssetService") {
                    lua.create_userdata(Instance {
                        entity: asset_entity,
                    })
                    .map(LuaValue::UserData)
                } else {
                    Ok(LuaValue::Nil)
                }
            })(),
        ),
        _ => None,
    }
}
