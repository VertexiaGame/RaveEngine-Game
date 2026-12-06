use super::collisions::*;
use super::lifecycle::*;
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
use crate::scripting::vm::client_vm::ClientScriptVM;
use crate::scripting::vm::scheduler::{
    LuaScheduler, LuaTask, PreviousCollisions, ServiceEntities, yielded_to_wake,
};
use crate::scripting::vm::server_vm::{ServerScriptVM, WorldRef};
use avian3d::prelude::CollidingEntities;
use bevy::prelude::*;
use mlua::prelude::*;
use std::sync::{Arc, Mutex};

pub(crate) fn has_run_service_connections(
    registry: &crate::scripting::vm::scheduler::ScriptRegistry,
    workspace_entity: Option<Entity>,
) -> bool {
    let Some(workspace_entity) = workspace_entity else {
        return false;
    };
    registry
        .connections
        .contains_key(&(workspace_entity, "Heartbeat"))
        || registry
            .connections
            .contains_key(&(workspace_entity, "Stepped"))
}

pub(crate) fn cached_workspace_entity(world: &World) -> Option<Entity> {
    world
        .get_resource::<ServiceEntities>()
        .and_then(|cache| cache.workspace)
        .or_else(|| crate::scripting::userdata::instance::find_service_entity(world, "Workspace"))
}

pub fn trigger_run_service_events(world: &mut World) {
    let delta_secs = {
        let time = world.resource::<Time>();
        time.delta_secs()
    };

    let server_has_work = world.get_resource::<ServerScriptVM>().is_some_and(|vm| {
        has_run_service_connections(&vm.registry.lock().unwrap(), cached_workspace_entity(world))
            || crate::scripting::vm::scheduler::scheduler_has_work(&vm.scheduler)
    });
    let client_has_work = world.get_resource::<ClientScriptVM>().is_some_and(|vm| {
        has_run_service_connections(&vm.registry.lock().unwrap(), cached_workspace_entity(world))
            || crate::scripting::vm::scheduler::scheduler_has_work(&vm.scheduler)
    });

    if server_has_work {
        if let Some(server_vm) = world.remove_resource::<ServerScriptVM>() {
            server_vm.lua.set_app_data(WorldRef(world as *mut World));

            let mut callbacks = Vec::new();
            {
                let registry = server_vm.registry.lock().unwrap();
                let workspace_entity =
                    cached_workspace_entity(world).unwrap_or(Entity::PLACEHOLDER);

                let drain = |event: &'static str, out: &mut Vec<(Arc<mlua::RegistryKey>, LuaFunction, LuaValue)>| {
                    collect_signal_callbacks(&server_vm.lua, &registry, (workspace_entity, event), |_| {
                        Ok(LuaValue::Number(delta_secs as f64))
                    }, out);
                };
                drain("Heartbeat", &mut callbacks);
                drain("Stepped", &mut callbacks);
            }

            for (key, func, arg) in callbacks {
                spawn_and_run_callback(
                    &server_vm.lua,
                    &server_vm.scheduler,
                    func,
                    arg,
                    &key,
                    "RunService".to_string(),
                );
            }

            crate::scripting::vm::scheduler::run_scheduler_tick(
                &server_vm.scheduler,
                &server_vm.lua,
            );

            world.insert_resource(server_vm);
        }
    }

    if client_has_work {
        if let Some(client_vm) = world.remove_resource::<ClientScriptVM>() {
            client_vm.lua.set_app_data(WorldRef(world as *mut World));

            let mut callbacks = Vec::new();
            {
                let registry = client_vm.registry.lock().unwrap();
                let workspace_entity =
                    cached_workspace_entity(world).unwrap_or(Entity::PLACEHOLDER);

                let drain = |event: &'static str, out: &mut Vec<(Arc<mlua::RegistryKey>, LuaFunction, LuaValue)>| {
                    collect_signal_callbacks(&client_vm.lua, &registry, (workspace_entity, event), |_| {
                        Ok(LuaValue::Number(delta_secs as f64))
                    }, out);
                };
                drain("Heartbeat", &mut callbacks);
                drain("Stepped", &mut callbacks);
            }

            for (key, func, arg) in callbacks {
                spawn_and_run_callback(
                    &client_vm.lua,
                    &client_vm.scheduler,
                    func,
                    arg,
                    &key,
                    "RunService".to_string(),
                );
            }

            crate::scripting::vm::scheduler::run_scheduler_tick(
                &client_vm.scheduler,
                &client_vm.lua,
            );

            world.insert_resource(client_vm);
        }
    }
}

pub(crate) fn cache_service_entities(
    mut cache: ResMut<ServiceEntities>,
    names: Query<(Entity, &Name)>,
    changed_names: Query<(Entity, &Name), Changed<Name>>,
    mut initialized: Local<bool>,
) {
    let mut rescan = !*initialized;
    *initialized = true;
    if cache.workspace.is_some_and(
        |entity| !matches!(names.get(entity), Ok((_, name)) if name.as_str() == "Workspace"),
    ) {
        cache.workspace = None;
        rescan = true;
    }
    if cache.players.is_some_and(
        |entity| !matches!(names.get(entity), Ok((_, name)) if name.as_str() == "Players"),
    ) {
        cache.players = None;
        rescan = true;
    }
    if cache.lighting.is_some_and(
        |entity| !matches!(names.get(entity), Ok((_, name)) if name.as_str() == "Lighting"),
    ) {
        cache.lighting = None;
        rescan = true;
    }
    if cache.asset_service.is_some_and(
        |entity| !matches!(names.get(entity), Ok((_, name)) if name.as_str() == "AssetService"),
    ) {
        cache.asset_service = None;
        rescan = true;
    }

    if cache.workspace.is_some()
        && cache.players.is_some()
        && cache.lighting.is_some()
        && cache.asset_service.is_some()
    {
        return;
    }

    let mut remember_service = |(entity, name): (Entity, &Name)| {
        match name.as_str() {
            "Workspace" if cache.workspace.is_none() => cache.workspace = Some(entity),
            "Players" if cache.players.is_none() => cache.players = Some(entity),
            "Lighting" if cache.lighting.is_none() => cache.lighting = Some(entity),
            "AssetService" if cache.asset_service.is_none() => cache.asset_service = Some(entity),
            _ => {}
        }
    };
    if rescan {
        names.iter().for_each(&mut remember_service);
    } else {
        changed_names.iter().for_each(&mut remember_service);
    }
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
