use super::collisions::collect_signal_callbacks;
use super::lifecycle::spawn_and_run_callback;
use crate::common::net::components::{
    AssetServiceContainer, LightingServiceContainer, PlayersServiceContainer,
};
use crate::scripting::ecs::WorkspaceRoot;
use crate::scripting::userdata::instance::find_service_entity;
use crate::scripting::vm::client_vm::ClientScriptVM;
use crate::scripting::vm::scheduler::{
    LuaScheduler, ScriptRegistry, ServiceEntities, run_scheduler_tick, scheduler_has_work,
};
use crate::scripting::vm::server_vm::{ServerScriptVM, WorldRef};
use bevy::prelude::*;
use mlua::prelude::*;
use std::sync::{Arc, Mutex};

fn has_work(
    registry: &Mutex<ScriptRegistry>,
    scheduler: &Arc<Mutex<LuaScheduler>>,
    workspace: Entity,
) -> bool {
    let registry = registry.lock().unwrap();
    registry.connections.contains_key(&(workspace, "Heartbeat"))
        || registry.connections.contains_key(&(workspace, "Stepped"))
        || scheduler_has_work(scheduler)
}

fn run_frame(
    lua: &Lua,
    scheduler: &Arc<Mutex<LuaScheduler>>,
    registry: &Mutex<ScriptRegistry>,
    workspace: Entity,
    elapsed: f64,
    delta: f64,
) {
    let mut callbacks = Vec::new();
    {
        let registry = registry.lock().unwrap();
        collect_signal_callbacks(
            lua,
            &registry,
            (workspace, "Heartbeat"),
            |_| Ok(LuaMultiValue::from_vec(vec![LuaValue::Number(delta)])),
            &mut callbacks,
        );
        collect_signal_callbacks(
            lua,
            &registry,
            (workspace, "Stepped"),
            |_| {
                Ok(LuaMultiValue::from_vec(vec![
                    LuaValue::Number(elapsed),
                    LuaValue::Number(delta),
                ]))
            },
            &mut callbacks,
        );
    }

    for (key, function, args) in callbacks {
        spawn_and_run_callback(
            lua,
            scheduler,
            function,
            args,
            &key,
            "RunService".to_owned(),
        );
    }
    run_scheduler_tick(scheduler, lua);
}

pub fn trigger_run_service_events(world: &mut World) {
    let time = world.resource::<Time>();
    let (elapsed, delta) = (time.elapsed_secs_f64(), time.delta_secs_f64());
    let workspace = find_service_entity(world, "Workspace").unwrap_or(Entity::PLACEHOLDER);

    if world
        .get_resource::<ServerScriptVM>()
        .is_some_and(|vm| has_work(&vm.registry, &vm.scheduler, workspace))
        && let Some(vm) = world.remove_resource::<ServerScriptVM>()
    {
        vm.lua.set_app_data(WorldRef(world as *mut World));
        run_frame(
            &vm.lua,
            &vm.scheduler,
            &vm.registry,
            workspace,
            elapsed,
            delta,
        );
        world.insert_resource(vm);
    }

    if world
        .get_resource::<ClientScriptVM>()
        .is_some_and(|vm| has_work(&vm.registry, &vm.scheduler, workspace))
        && let Some(vm) = world.remove_resource::<ClientScriptVM>()
    {
        vm.lua.set_app_data(WorldRef(world as *mut World));
        run_frame(
            &vm.lua,
            &vm.scheduler,
            &vm.registry,
            workspace,
            elapsed,
            delta,
        );
        world.insert_resource(vm);
    }
}

pub(crate) fn cache_service_entities(
    mut cache: ResMut<ServiceEntities>,
    workspace: Query<Entity, With<WorkspaceRoot>>,
    players: Query<Entity, With<PlayersServiceContainer>>,
    lighting: Query<Entity, With<LightingServiceContainer>>,
    assets: Query<Entity, With<AssetServiceContainer>>,
    starter_pack: Query<Entity, With<crate::common::game::tools::StarterPack>>,
) {
    cache.workspace = workspace.iter().next();
    cache.players = players.iter().next();
    cache.lighting = lighting.iter().next();
    cache.asset_service = assets.iter().next();
    cache.starter_pack = starter_pack.iter().next();
}

pub(crate) fn sweep_stale_connections(world: &mut World) {
    let server_has_connections = world
        .get_resource::<ServerScriptVM>()
        .is_some_and(|vm| !vm.registry.lock().unwrap().connections.is_empty());
    let client_has_connections = world
        .get_resource::<ClientScriptVM>()
        .is_some_and(|vm| !vm.registry.lock().unwrap().connections.is_empty());

    if server_has_connections {
        if let Some(server_vm) = world.remove_resource::<ServerScriptVM>() {
            crate::scripting::vm::scheduler::sweep_stale_connections(
                &server_vm.lua,
                &server_vm.registry,
                world,
            );
            world.insert_resource(server_vm);
        }
    }
    if client_has_connections {
        if let Some(client_vm) = world.remove_resource::<ClientScriptVM>() {
            crate::scripting::vm::scheduler::sweep_stale_connections(
                &client_vm.lua,
                &client_vm.registry,
                world,
            );
            world.insert_resource(client_vm);
        }
    }
}
