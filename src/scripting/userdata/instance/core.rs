use crate::common::game::tools::{Backpack, StarterPack, Tool};
use crate::common::game::bricks::components::Brick;
use crate::common::net::components::{
    AssetServiceContainer, LightingServiceContainer, Player, PlayersServiceContainer,
};
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript, WorkspaceRoot};
use bevy::prelude::*;
use mlua::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Instance {
    pub entity: Entity,
}

pub(crate) fn to_studs(meters: f32) -> f32 {
    let studs = meters / 0.28;
    (studs * 10000.0).round() / 10000.0
}

pub fn class_name_of(world: &World, entity: Entity) -> &'static str {
    use crate::scripting::plugin::player_life::{
        CharacterModel, CharacterRootPart, ForceField, Humanoid,
    };
    if world.get::<Humanoid>(entity).is_some() {
        return "Humanoid";
    }
    if world.get::<CharacterModel>(entity).is_some()
        || world.get::<crate::common::game::detectors::Model>(entity).is_some()
    {
        return "Model";
    }
    if let Some(detector) = world.get::<crate::common::game::detectors::ClickDetector>(entity) {
        return detector.class_name();
    }
    if world.get::<ForceField>(entity).is_some() {
        return "ForceField";
    }
    if world.get::<CharacterRootPart>(entity).is_some() {
        return "Part";
    }
    if world.get::<Tool>(entity).is_some() {
        return "Tool";
    }
    if world.get::<Backpack>(entity).is_some() {
        return "Backpack";
    }
    if world.get::<StarterPack>(entity).is_some() {
        return "StarterPack";
    }
    if world.get::<WorkspaceRoot>(entity).is_some() {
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
    if world
        .get::<crate::common::game::bricks::components::SpawnLocation>(entity)
        .is_some()
    {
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
    if world.get::<crate::scripting::ecs::RemoteEvent>(entity).is_some() {
        return "RemoteEvent";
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
    use crate::scripting::vm::scheduler::ServiceEntities;
    let (marker, cached): (_, fn(&ServiceEntities) -> Option<Entity>) = match service_name {
        "Workspace" => (world.component_id::<WorkspaceRoot>(), |cache| {
            cache.workspace
        }),
        "Players" => (world.component_id::<PlayersServiceContainer>(), |cache| {
            cache.players
        }),
        "Lighting" => (world.component_id::<LightingServiceContainer>(), |cache| {
            cache.lighting
        }),
        "StarterPack" => (world.component_id::<StarterPack>(), |cache| cache.starter_pack),
        "AssetService" => (world.component_id::<AssetServiceContainer>(), |cache| {
            cache.asset_service
        }),
        _ => return None,
    };
    let marker = marker?;
    let cached = world.get_resource::<ServiceEntities>().and_then(cached);
    cached
        .filter(|&entity| {
            world
                .get_entity(entity)
                .is_ok_and(|instance| instance.contains_id(marker))
        })
        .or_else(|| {
            world
                .archetypes()
                .iter()
                .filter(|archetype| archetype.contains(marker))
                .find_map(|archetype| archetype.entities().first().map(|entity| entity.id()))
        })
}

pub(super) fn is_service(world: &World, entity: Entity) -> bool {
    world.get::<WorkspaceRoot>(entity).is_some()
        || world.get::<StarterPack>(entity).is_some()
        || world.get::<PlayersServiceContainer>(entity).is_some()
        || world.get::<LightingServiceContainer>(entity).is_some()
        || world.get::<AssetServiceContainer>(entity).is_some()
}

pub(super) fn is_engine_owned(world: &World, entity: Entity) -> bool {
    use crate::scripting::plugin::player_life::{CharacterModel, CharacterRootPart, Humanoid};
    is_service(world, entity)
        || world.get::<Backpack>(entity).is_some()
        || world.get::<Player>(entity).is_some()
        || world.get::<CharacterModel>(entity).is_some()
        || world.get::<CharacterRootPart>(entity).is_some()
        || world.get::<Humanoid>(entity).is_some()
}

pub(crate) fn try_get_service(lua: &Lua, world: &World, key: &str) -> Option<LuaResult<LuaValue>> {
    if !matches!(key, "Workspace" | "Players" | "Lighting" | "AssetService" | "StarterPack") {
        return None;
    }
    Some(match find_service_entity(world, key) {
        Some(_) if key == "Workspace" => lua
            .create_userdata(crate::scripting::services::workspace::WorkspaceService)
            .map(LuaValue::UserData),
        Some(_) if key == "StarterPack" => lua
            .create_userdata(crate::scripting::services::starter_pack::StarterPackService)
            .map(LuaValue::UserData),
        Some(entity) => lua
            .create_userdata(Instance { entity })
            .map(LuaValue::UserData),
        None => Ok(LuaValue::Nil),
    })
}
