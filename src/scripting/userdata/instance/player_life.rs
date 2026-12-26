use super::{Instance, RBXScriptSignal};
use crate::common::net::player_life::PlayerLife;
use crate::scripting::plugin::player_life::{CharacterLink, CharacterModel, ForceField, Humanoid};
use crate::scripting::services::players::{GET_PLAYER_FROM_CHARACTER, LOCAL_PLAYER};
use crate::scripting::vm::client_vm::ClientScriptContext;
use crate::scripting::vm::server_vm::WorldRef;
use crate::server::player::life::{HealthAction, HealthChanges};
use bevy::prelude::*;
use mlua::prelude::*;

pub(crate) fn register_health_enum(lua: &Lua) -> LuaResult<()> {
    let enums = lua.create_table()?;
    super::detectors::register_enum(lua, &enums, "HumanoidStateType", [("Running", 8), ("Dead", 15)])?;
    super::detectors::register_enums(lua, &enums)?;
    super::detectors::register_enum(lua, &enums, "RaycastFilterType", [("Exclude", 0), ("Include", 1)])?;
    enums.set_readonly(true);
    lua.globals().set("Enum", enums)
}

pub(crate) fn state_item(lua: &Lua, alive: bool) -> LuaResult<LuaTable> {
    lua.globals()
        .get::<LuaTable>("Enum")?
        .get::<LuaTable>("HumanoidStateType")?
        .get(if alive { "Running" } else { "Dead" })
}

fn humanoid_life(world: &World, humanoid: &Humanoid) -> PlayerLife {
    world
        .get::<PlayerLife>(humanoid.player)
        .copied()
        .filter(|life| life.generation() == humanoid.generation)
        .unwrap_or(humanoid.last_life)
}

fn signal(lua: &Lua, entity: Entity, name: &'static str) -> LuaResult<LuaValue> {
    lua.create_userdata(RBXScriptSignal { name, entity })
        .map(LuaValue::UserData)
}

pub(super) fn get(
    lua: &Lua,
    world: &World,
    entity: Entity,
    key: &str,
) -> Option<LuaResult<LuaValue>> {
    use crate::common::net::components::{Player, PlayersServiceContainer};
    if world.get::<Player>(entity).is_some() {
        return match key {
            "GetMouse" if lua.app_data_ref::<ClientScriptContext>().is_some()
                && world.get::<crate::client::LocalPlayer>(entity).is_some() => Some(
                lua.create_function(move |lua, _: LuaMultiValue| crate::scripting::userdata::mouse::Mouse::get(lua, entity))
                    .map(LuaValue::Function),
            ),
            "Character" => Some(match world.get::<CharacterLink>(entity) {
                Some(link) => lua
                    .create_userdata(Instance { entity: link.model })
                    .map(LuaValue::UserData),
                None => Ok(LuaValue::Nil),
            }),
            "CharacterAdded" => Some(signal(lua, entity, "CharacterAdded")),
            "CharacterRemoving" => Some(signal(lua, entity, "CharacterRemoving")),
            _ => None,
        };
    }
    if world.get::<PlayersServiceContainer>(entity).is_some() {
        return match key {
            LOCAL_PLAYER => Some((|| {
                let player = world
                    .archetypes()
                    .iter()
                    .flat_map(|archetype| archetype.entities())
                    .map(|location| location.id())
                    .find(|entity| world.get::<crate::client::LocalPlayer>(*entity).is_some());
                match player {
                    Some(entity) => lua
                        .create_userdata(Instance { entity })
                        .map(LuaValue::UserData),
                    None => Ok(LuaValue::Nil),
                }
            })()),
            GET_PLAYER_FROM_CHARACTER => Some(
                lua.create_function(|lua, (_service, character): (LuaValue, LuaAnyUserData)| {
                    let character = character.borrow::<Instance>()?;
                    let world_ref = lua.app_data_ref::<WorldRef>().unwrap();
                    let world = unsafe { &*world_ref.0 };
                    Ok(world
                        .get::<CharacterModel>(character.entity)
                        .filter(|model| world.get::<Player>(model.0).is_some())
                        .map(|model| Instance { entity: model.0 }))
                })
                .map(LuaValue::Function),
            ),
            _ => None,
        };
    }
    if world.get::<CharacterModel>(entity).is_some()
        && let Some(child) = world
            .get::<Children>(entity)
            .into_iter()
            .flatten()
            .copied()
            .find(|child| {
                world
                    .get::<Name>(*child)
                    .is_some_and(|name| name.as_str() == key)
            })
    {
        return Some(
            lua.create_userdata(Instance { entity: child })
                .map(LuaValue::UserData),
        );
    }
    if matches!(key, "Position" | "CFrame")
        && world.get::<crate::scripting::plugin::player_life::CharacterRootPart>(entity).is_some()
    {
        let model = world.get::<ChildOf>(entity)?.parent();
        let owner = world.get::<CharacterModel>(model)?.0;
        let pose = world.get::<Transform>(owner)?;
        let position = pose.translation / crate::scripting::userdata::raycast::STUD;
        return Some(if key == "Position" {
            crate::scripting::userdata::vector3::Vector3(position).into_lua(lua)
        } else {
            crate::scripting::userdata::cframe::CFrame { position, rotation: pose.rotation }.into_lua(lua)
        });
    }
    let humanoid = world.get::<Humanoid>(entity)?;
    match key {
        "Health" => Some(Ok(LuaValue::Number(
            humanoid_life(world, humanoid).health().into(),
        ))),
        "MaxHealth" => Some(Ok(LuaValue::Number(
            humanoid_life(world, humanoid).max_health().into(),
        ))),
        "HealthChanged" => Some(signal(lua, entity, "HealthChanged")),
        "Died" => Some(signal(lua, entity, "Died")),
        "StateChanged" => Some(signal(lua, entity, "StateChanged")),
        "GetState" => Some(
            lua.create_function(move |lua, _: LuaValue| {
                let world_ref = lua.app_data_ref::<WorldRef>().unwrap();
                let world = unsafe { &*world_ref.0 };
                let humanoid = world.get::<Humanoid>(entity).ok_or_else(destroyed)?;
                state_item(lua, humanoid_life(world, humanoid).is_alive())
            })
            .map(LuaValue::Function),
        ),
        "TakeDamage" => Some(
            lua.create_function(move |lua, (_, amount): (LuaAnyUserData, f32)| {
                let world_ref = lua.app_data_ref::<WorldRef>().unwrap();
                let world = unsafe { &mut *world_ref.0 };
                let humanoid = world
                    .get::<Humanoid>(entity)
                    .copied()
                    .ok_or_else(destroyed)?;
                if !has_force_field(world, entity) {
                    mutate_health(lua, world, humanoid, HealthAction::Damage(amount))?;
                }
                Ok(())
            })
            .map(LuaValue::Function),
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
    let humanoid = world.get::<Humanoid>(entity).copied()?;
    if !matches!(key, "Health" | "MaxHealth") {
        return None;
    }
    Some((|| {
        let value = f32::from_lua(value.clone(), lua)?;
        let action = if key == "Health" {
            HealthAction::SetHealth(value)
        } else {
            HealthAction::SetMaxHealth(value)
        };
        mutate_health(lua, world, humanoid, action)
    })())
}

fn mutate_health(
    lua: &Lua,
    world: &mut World,
    humanoid: Humanoid,
    action: HealthAction,
) -> LuaResult<()> {
    if lua.app_data_ref::<ClientScriptContext>().is_some() {
        return Ok(());
    }
    let mut query = world.query::<(&mut PlayerLife, &mut HealthChanges)>();
    if let Ok((mut life, mut changes)) = query.get_mut(world, humanoid.player)
        && life.generation() == humanoid.generation
    {
        changes.apply(&mut life, action);
    }
    Ok(())
}

fn has_force_field(world: &World, humanoid: Entity) -> bool {
    let mut parent = world.get::<ChildOf>(humanoid).map(ChildOf::parent);
    while let Some(entity) = parent {
        if world.get::<Children>(entity).is_some_and(|children| {
            children
                .iter()
                .any(|child| world.get::<ForceField>(child).is_some())
        }) {
            return true;
        }
        if super::hierarchy::is_workspace(world, entity) {
            break;
        }
        parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
    false
}

fn destroyed() -> mlua::Error {
    mlua::Error::RuntimeError("Humanoid has been destroyed".into())
}
