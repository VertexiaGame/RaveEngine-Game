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

pub(crate) fn spawn_and_run_callback(
    lua: &Lua,
    scheduler: &Arc<Mutex<LuaScheduler>>,
    func: LuaFunction,
    arg: impl mlua::IntoLuaMulti,
    callback_key: &Arc<mlua::RegistryKey>,
    source: String,
) {
    {
        let sched = scheduler.lock().unwrap();
        if sched.active_callbacks.contains(callback_key) {
            return;
        }
    }
    {
        let sched = scheduler.lock().unwrap();
        if sched.tasks.len() + sched.deferred.len()
            >= crate::scripting::vm::sandbox::MAX_PENDING_TASKS
        {
            return;
        }
    }
    if let Ok(thread) = lua.create_thread(func) {
        crate::scripting::vm::sandbox::reset_tick_budgets(lua);
        crate::scripting::vm::sandbox::set_caller_frame(lua, source.clone(), None);
        match thread.resume::<LuaValue>(arg) {
            Ok(yielded_val) => {
                if thread.status() == LuaThreadStatus::Resumable {
                    let wake = yielded_to_wake(yielded_val, std::time::Instant::now());
                    let mut sched = scheduler.lock().unwrap();
                    if let Ok(key) = lua.create_registry_value(thread) {
                        sched.active_callbacks.insert(callback_key.clone());
                        sched.tasks.push(LuaTask {
                            thread_key: key,
                            wake_time: wake,
                            callback_key: Some(callback_key.clone()),
                            source,
                        });
                    }
                }
            }
            Err(e) => {
                error!("Luau callback runtime error: {}", e);
                crate::scripting::output::push_error("Event", e.to_string());
            }
        }
    }
}

pub(crate) fn start_script(
    lua: &Lua,
    scheduler: &Arc<Mutex<LuaScheduler>>,
    entity: Entity,
    code: String,
    kind: &str,
) {
    let chunk_name = format!("{kind}[{entity}]");
    {
        let sched = scheduler.lock().unwrap();
        if sched.tasks.len() + sched.deferred.len()
            >= crate::scripting::vm::sandbox::MAX_PENDING_TASKS
        {
            warn!("Luau {kind} rejected: pending task limit reached");
            return;
        }
    }
    match crate::scripting::vm::compiler::compile_code(lua, &code, &chunk_name) {
        Ok(func) => {
            let script_env = match lua.create_table() {
                Ok(t) => t,
                Err(_) => return,
            };
            let meta = match lua.create_table() {
                Ok(m) => m,
                Err(_) => return,
            };
            let globals = lua.globals();
            let _ = meta.set("__index", globals);
            let _ = script_env.set_metatable(Some(meta));

            let script_instance = crate::scripting::userdata::instance::Instance { entity };
            let _ = script_env.set("script", script_instance);

            let _ = func.set_environment(script_env);

            crate::scripting::output::record_script_start();

            crate::scripting::vm::sandbox::reset_tick_budgets(lua);
            crate::scripting::vm::sandbox::set_caller_frame(lua, chunk_name.clone(), None);

            match lua.create_thread(func) {
                Ok(thread) => match thread.resume::<LuaValue>(()) {
                    Ok(yielded_val) => {
                        if thread.status() == LuaThreadStatus::Resumable {
                            let wake = yielded_to_wake(yielded_val, std::time::Instant::now());
                            let mut sched = scheduler.lock().unwrap();
                            if let Ok(key) = lua.create_registry_value(thread) {
                                sched.tasks.push(LuaTask {
                                    thread_key: key,
                                    wake_time: wake,
                                    callback_key: None,
                                    source: chunk_name.clone(),
                                });
                            }
                        }
                    }
                    Err(e) => {
                        error!("Luau {kind} runtime error: {}", e);
                        crate::scripting::output::push_error(&chunk_name, e.to_string());
                    }
                },
                Err(e) => {
                    error!("Failed to create thread for {kind}: {}", e);
                    crate::scripting::output::push_error(
                        &chunk_name,
                        format!("Failed to create thread: {}", e),
                    );
                }
            }
        }
        Err(e) => {
            error!("Luau {kind} compile error: {}", e);
            crate::scripting::output::push_error(&chunk_name, format!("Compile error: {}", e));
        }
    }
}

pub fn discover_and_run_server_scripts(world: &mut World) {
    let mut scripts_to_run = Vec::new();
    let mut query = world.query_filtered::<(Entity, &mut ServerScript), Changed<ServerScript>>();
    for (entity, mut script) in query.iter_mut(world) {
        if script.code != script.running_code {
            script.started = false;
        }
        if !script.started && script.enabled {
            script.running_code = script.code.clone();
            script.started = true;
            scripts_to_run.push((entity, script.code.clone()));
        }
    }

    if scripts_to_run.is_empty() {
        return;
    }

    if let Some(server_vm) = world.remove_resource::<ServerScriptVM>() {
        server_vm.lua.set_app_data(WorldRef(world as *mut World));

        for (entity, code) in scripts_to_run {
            start_script(
                &server_vm.lua,
                &server_vm.scheduler,
                entity,
                code,
                "ServerScript",
            );
        }

        world.insert_resource(server_vm);
    }
}

pub fn discover_and_run_local_scripts(world: &mut World) {
    let mut scripts_to_run = Vec::new();
    let mut query = world.query_filtered::<(Entity, &mut LocalScript), Changed<LocalScript>>();
    for (entity, mut script) in query.iter_mut(world) {
        if script.code != script.running_code {
            script.started = false;
        }
        if !script.started && script.enabled {
            script.running_code = script.code.clone();
            script.started = true;
            scripts_to_run.push((entity, script.code.clone()));
        }
    }

    if scripts_to_run.is_empty() {
        return;
    }

    if let Some(client_vm) = world.remove_resource::<ClientScriptVM>() {
        client_vm.lua.set_app_data(WorldRef(world as *mut World));

        for (entity, code) in scripts_to_run {
            start_script(
                &client_vm.lua,
                &client_vm.scheduler,
                entity,
                code,
                "LocalScript",
            );
        }

        world.insert_resource(client_vm);
    }
}
