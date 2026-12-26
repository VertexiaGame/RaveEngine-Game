use crate::scripting::ecs::{DetachedInstance, LocalScript, ServerScript};
use crate::scripting::vm::client_vm::ClientScriptVM;
use crate::scripting::vm::sandbox::resume_owned_thread;
use crate::scripting::vm::scheduler::{
    LuaScheduler, LuaTask, PreviousCollisions, ServiceEntities, yielded_to_wake,
};
use crate::scripting::vm::server_vm::{ServerScriptVM, WorldRef};
use avian3d::prelude::CollidingEntities;
use bevy::prelude::*;
use mlua::prelude::*;
use std::sync::{Arc, Mutex, Weak};

pub(crate) fn spawn_and_run_callback(
    lua: &Lua,
    scheduler: &Arc<Mutex<LuaScheduler>>,
    func: LuaFunction,
    arg: impl mlua::IntoLuaMulti,
    pending_callback: &Weak<mlua::RegistryKey>,
    source: String,
) {
    let Some(callback_key) = pending_callback.upgrade() else {
        return;
    };
    {
        let sched = scheduler.lock().unwrap();
        if sched.active_callbacks.contains(&callback_key) || !sched.has_capacity() {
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
                            owner: None,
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
        if !sched.has_capacity() {
            warn!("Luau {kind} rejected: pending task limit reached");
            return;
        }
    }
    let script_instance = crate::scripting::userdata::instance::Instance { entity };
    match crate::scripting::vm::compiler::compile_script(lua, &code, &chunk_name, script_instance) {
        Ok(func) => {
            crate::scripting::output::record_script_start();

            crate::scripting::vm::sandbox::reset_tick_budgets(lua);
            crate::scripting::vm::sandbox::set_caller_frame(lua, chunk_name.clone(), None);

            match lua.create_thread(func) {
                Ok(thread) => match resume_owned_thread(lua, &thread, (), Some(entity)) {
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
                                    owner: Some(entity),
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
    let mut query = world.query_filtered::<(Entity, &mut ServerScript), (Changed<ServerScript>, Without<DetachedInstance>)>();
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
            if world.get::<ServerScript>(entity).is_none() {
                continue;
            }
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
    if !world.contains_resource::<ClientScriptVM>() {
        return;
    }
    let mut scripts_to_run = Vec::new();
    let mut query = world.query_filtered::<(Entity, &mut LocalScript), (Changed<LocalScript>, Without<DetachedInstance>)>();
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
            if world.get::<LocalScript>(entity).is_none() {
                continue;
            }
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
