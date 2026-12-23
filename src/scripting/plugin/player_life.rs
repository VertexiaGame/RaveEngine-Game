use super::lifecycle::spawn_and_run_callback;
use crate::common::net::components::Player;
use crate::common::net::player_life::PlayerLife;
use crate::scripting::userdata::instance::{Instance, find_service_entity};
use crate::scripting::vm::client_vm::ClientScriptVM;
use crate::scripting::vm::scheduler::{LuaScheduler, ScriptRegistry};
use crate::scripting::vm::server_vm::{ServerScriptVM, WorldRef};
use crate::server::player::life::{HealthChange, HealthChanges};
use bevy::prelude::*;
use mlua::{IntoLua, prelude::*};
use std::sync::{Arc, Mutex};

#[derive(Component)]
pub(crate) struct CharacterLink {
    pub model: Entity,
    pub root_part: Entity,
    humanoid: Entity,
    observed: PlayerLife,
    pending_added: bool,
}

#[derive(Component)]
pub(crate) struct CharacterModel(pub Entity);

#[derive(Component)]
pub(crate) struct CharacterRootPart;

#[derive(Component, Clone, Copy)]
pub(crate) struct Humanoid {
    pub player: Entity,
    pub generation: u32,
    pub last_life: PlayerLife,
}

#[derive(Component, Clone, Copy)]
pub(crate) struct ForceField;

pub(crate) fn prepare_characters(world: &mut World) {
    let mut existing = world.query::<(Entity, &CharacterModel)>();
    let removed: Vec<_> = existing
        .iter(world)
        .filter(|(_, model)| world.get::<PlayerLife>(model.0).is_none())
        .map(|(model, owner)| (model, owner.0))
        .collect();
    for (model, player) in removed {
        dispatch(
            world,
            player,
            "CharacterRemoving",
            Some(Instance { entity: model }),
        );
        world.despawn(model);
    }

    let mut query = world.query::<(Entity, &Player, &PlayerLife, Option<&CharacterLink>)>();
    let to_spawn: Vec<_> = query
        .iter(world)
        .filter(|(_, _, life, link)| {
            link.is_none_or(|link| {
                link.observed.generation() != life.generation()
                    || world.get::<Humanoid>(link.humanoid).is_none()
            })
        })
        .map(|(player, info, life, link)| {
            (
                player,
                info.username.clone(),
                *life,
                link.map(|link| link.model),
            )
        })
        .collect();
    if to_spawn.is_empty() {
        return;
    }
    let workspace = find_service_entity(world, "Workspace");
    for (player, username, life, previous) in to_spawn {
        if let Some(model) = previous
            && world.get::<CharacterModel>(model).is_some()
        {
            dispatch(
                world,
                player,
                "CharacterRemoving",
                Some(Instance { entity: model }),
            );
            world.despawn(model);
        }
        if world.get::<Player>(player).is_none() {
            continue;
        }
        let model = world
            .spawn((Name::new(username), CharacterModel(player)))
            .id();
        if let Some(workspace) = workspace
            && world.get_entity(workspace).is_ok()
        {
            world.entity_mut(model).insert(ChildOf(workspace));
        }
        let humanoid = world
            .spawn((
                Name::new("Humanoid"),
                ChildOf(model),
                Humanoid {
                    player,
                    generation: life.generation(),
                    last_life: life,
                },
            ))
            .id();
        let root_part = world
            .spawn((
                Name::new("HumanoidRootPart"),
                ChildOf(model),
                CharacterRootPart,
            ))
            .id();
        world.entity_mut(player).insert(CharacterLink {
            model,
            root_part,
            humanoid,
            observed: life,
            pending_added: true,
        });
    }
}

pub(super) fn dispatch_character_added(world: &mut World) {
    let mut query = world.query::<(Entity, &mut CharacterLink)>();
    let added: Vec<_> = query
        .iter_mut(world)
        .filter_map(|(player, mut character)| {
            std::mem::take(&mut character.pending_added).then_some((player, character.model))
        })
        .collect();
    for (player, model) in added {
        dispatch(
            world,
            player,
            "CharacterAdded",
            Some(Instance { entity: model }),
        );
    }
}

pub(crate) fn dispatch_health_signals(world: &mut World) {
    let mut query = world.query::<(
        Entity,
        &PlayerLife,
        &mut CharacterLink,
        Option<&mut HealthChanges>,
    )>();
    let mut changed = Vec::new();
    let mut snapshots = Vec::new();
    for (_, life, mut character, changes) in query.iter_mut(world) {
        if let Some(mut changes) = changes {
            changed.extend(
                changes
                    .0
                    .drain(..)
                    .map(|change| (character.humanoid, change)),
            );
        } else if character.observed.health() != life.health()
            || character.observed.max_health() != life.max_health()
        {
            changed.push((
                character.humanoid,
                HealthChange {
                    health: life.health(),
                    died: character.observed.is_alive() && !life.is_alive(),
                },
            ));
        }
        if character.observed != *life {
            character.observed = *life;
            snapshots.push((character.humanoid, *life));
        }
    }

    for (entity, life) in snapshots {
        if let Some(mut humanoid) = world.get_mut::<Humanoid>(entity) {
            humanoid.last_life = life;
        }
    }
    for (humanoid, change) in changed {
        dispatch(world, humanoid, "HealthChanged", Some(change.health));
        if change.died {
            use crate::scripting::userdata::instance::player_life::state_item;
            dispatch_args(world, humanoid, "StateChanged", |lua| {
                Ok(LuaMultiValue::from_vec(vec![
                    LuaValue::Table(state_item(lua, true)?),
                    LuaValue::Table(state_item(lua, false)?),
                ]))
            });
            dispatch_args(world, humanoid, "Died", |_| Ok(LuaMultiValue::new()));
        }
    }
}

fn dispatch<T: IntoLua + Copy>(
    world: &mut World,
    entity: Entity,
    event: &'static str,
    arg: Option<T>,
) {
    dispatch_args(world, entity, event, |lua| {
        Ok(LuaMultiValue::from_iter(
            arg.map(|value| value.into_lua(lua)).transpose()?,
        ))
    });
}

pub(crate) fn dispatch_args(
    world: &mut World,
    entity: Entity,
    event: &'static str,
    args: impl Fn(&Lua) -> LuaResult<LuaMultiValue>,
) {
    let server = world.remove_resource::<ServerScriptVM>();
    let client = world.remove_resource::<ClientScriptVM>();
    if let Some(vm) = &server {
        dispatch_to_vm(
            world,
            &vm.lua,
            &vm.scheduler,
            &vm.registry,
            entity,
            event,
            &args,
        );
    }
    if let Some(vm) = &client {
        dispatch_to_vm(
            world,
            &vm.lua,
            &vm.scheduler,
            &vm.registry,
            entity,
            event,
            &args,
        );
    }
    if let Some(vm) = server {
        world.insert_resource(vm);
    }
    if let Some(vm) = client {
        world.insert_resource(vm);
    }
}

fn dispatch_to_vm(
    world: &mut World,
    lua: &Lua,
    scheduler: &Arc<Mutex<LuaScheduler>>,
    registry: &Arc<Mutex<ScriptRegistry>>,
    entity: Entity,
    event: &'static str,
    args: &impl Fn(&Lua) -> LuaResult<LuaMultiValue>,
) {
    lua.set_app_data(WorldRef(world as *mut World));
    let keys = registry
        .lock()
        .unwrap()
        .connections
        .get(&(entity, event))
        .map(|keys| keys.iter().map(Arc::downgrade).collect::<Vec<_>>())
        .unwrap_or_default();
    for key in keys {
        if let Some(registered) = key.upgrade()
            && let Ok(callback) = lua.registry_value::<LuaFunction>(&registered)
            && let Ok(args) = args(lua)
        {
            spawn_and_run_callback(lua, scheduler, callback, args, &key, event.to_owned());
        }
    }
}
