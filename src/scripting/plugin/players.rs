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

pub fn detect_player_added_events(world: &mut World) {
    let mut joined = Vec::new();
    {
        let mut query = world.query_filtered::<
            (Entity, &crate::common::net::components::Player),
            Added<crate::common::net::components::Player>,
        >();
        for (entity, _) in query.iter(world) {
            joined.push(entity);
        }
    }

    if joined.is_empty() {
        return;
    }

    if let Some(server_vm) = world.remove_resource::<ServerScriptVM>() {
        server_vm.lua.set_app_data(WorldRef(world as *mut World));

        let mut callbacks = Vec::new();
        {
            let registry = server_vm.registry.lock().unwrap();
            let players_entity =
                crate::scripting::userdata::instance::find_service_entity(world, "Players")
                    .unwrap_or(Entity::PLACEHOLDER);
            if let Some(keys) = registry.connections.get(&(players_entity, "PlayerAdded")) {
                for key in keys {
                    if let Ok(func) = server_vm.lua.registry_value::<LuaFunction>(&**key) {
                        for &entity in &joined {
                            if let Ok(inst) = server_vm.lua.create_userdata(
                                crate::scripting::userdata::instance::Instance { entity },
                            ) {
                                callbacks.push((
                                    Arc::downgrade(key),
                                    func.clone(),
                                    LuaValue::UserData(inst),
                                ));
                            }
                        }
                    }
                }
            }
        }

        for (key, func, arg) in callbacks {
            spawn_and_run_callback(
                &server_vm.lua,
                &server_vm.scheduler,
                func,
                arg,
                &key,
                "PlayerAdded".to_string(),
            );
        }

        world.insert_resource(server_vm);
    }

    if let Some(client_vm) = world.remove_resource::<ClientScriptVM>() {
        client_vm.lua.set_app_data(WorldRef(world as *mut World));

        let mut callbacks = Vec::new();
        {
            let registry = client_vm.registry.lock().unwrap();
            let players_entity =
                crate::scripting::userdata::instance::find_service_entity(world, "Players")
                    .unwrap_or(Entity::PLACEHOLDER);
            if let Some(keys) = registry.connections.get(&(players_entity, "PlayerAdded")) {
                for key in keys {
                    if let Ok(func) = client_vm.lua.registry_value::<LuaFunction>(&**key) {
                        for &entity in &joined {
                            if let Ok(inst) = client_vm.lua.create_userdata(
                                crate::scripting::userdata::instance::Instance { entity },
                            ) {
                                callbacks.push((
                                    Arc::downgrade(key),
                                    func.clone(),
                                    LuaValue::UserData(inst),
                                ));
                            }
                        }
                    }
                }
            }
        }

        for (key, func, arg) in callbacks {
            spawn_and_run_callback(
                &client_vm.lua,
                &client_vm.scheduler,
                func,
                arg,
                &key,
                "PlayerAdded".to_string(),
            );
        }

        world.insert_resource(client_vm);
    }
}
