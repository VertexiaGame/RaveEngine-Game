use super::Instance;
use crate::common::game::bricks::components::SpawnLocation;
use crate::common::net::components::Player;
use crate::scripting::vm::client_vm::ClientScriptContext;
use crate::server::player::spawn::RespawnLocation;
use bevy::prelude::*;
use mlua::{IntoLua, prelude::*};

pub(super) fn get(
    lua: &Lua,
    world: &World,
    entity: Entity,
    key: &str,
) -> Option<LuaResult<LuaValue>> {
    match key {
        "Enabled" => world
            .get::<SpawnLocation>(entity)
            .map(|spawn| spawn.enabled.into_lua(lua)),
        "RespawnLocation" if world.get::<Player>(entity).is_some() => Some(
            world
                .get::<RespawnLocation>(entity)
                .filter(|target| world.get::<SpawnLocation>(target.0).is_some())
                .map(|target| Instance { entity: target.0 })
                .into_lua(lua),
        ),
        _ => None,
    }
}

pub(super) fn set(
    lua: &Lua,
    world: &mut World,
    entity: Entity,
    key: &str,
    value: &LuaValue,
) -> Option<LuaResult<()>> {
    if key == "Enabled"
        && let Some(mut spawn) = world.get_mut::<SpawnLocation>(entity)
    {
        return Some(
            value
                .as_boolean()
                .ok_or_else(|| mlua::Error::RuntimeError("Enabled expects a boolean".into()))
                .map(|enabled| spawn.enabled = enabled),
        );
    }
    if key != "RespawnLocation" || world.get::<Player>(entity).is_none() {
        return None;
    }
    if lua.app_data_ref::<ClientScriptContext>().is_some() {
        return Some(Ok(()));
    }

    Some((|| {
        if matches!(value, LuaValue::Nil) {
            world.entity_mut(entity).remove::<RespawnLocation>();
            return Ok(());
        }
        let invalid =
            || mlua::Error::RuntimeError("RespawnLocation expects a SpawnLocation".into());
        let target = value
            .as_userdata()
            .ok_or_else(invalid)?
            .borrow::<Instance>()?
            .entity;
        if world.get::<SpawnLocation>(target).is_none() {
            return Err(invalid());
        }
        world.entity_mut(entity).insert(RespawnLocation(target));
        Ok(())
    })())
}
