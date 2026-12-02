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

pub(crate) fn collect_signal_callbacks(
    lua: &Lua,
    registry: &crate::scripting::vm::scheduler::ScriptRegistry,
    key: (bevy::prelude::Entity, &'static str),
    make_arg: impl Fn(&Lua) -> mlua::Result<LuaValue>,
    out: &mut Vec<(Arc<mlua::RegistryKey>, LuaFunction, LuaValue)>,
) {
    if let Some(keys) = registry.connections.get(&key) {
        for registry_key in keys {
            if let Ok(func) = lua.registry_value::<LuaFunction>(&**registry_key) {
                if let Ok(arg) = make_arg(lua) {
                    out.push((registry_key.clone(), func, arg));
                }
            }
        }
    }
}

pub fn detect_touched_collisions(
    world: &mut World,
    mut current: Local<std::collections::HashSet<(Entity, Entity)>>,
) {
    let removed: std::collections::HashSet<Entity> = world.removed::<CollidingEntities>().collect();
    if !removed.is_empty() {
        let mut history = world
            .get_resource_mut::<PreviousCollisions>()
            .expect("PreviousCollisions resource must exist");
        history
            .0
            .retain(|&(a, b)| !removed.contains(&a) && !removed.contains(&b));
    }

    current.clear();
    let mut changed_entities = std::collections::HashSet::new();
    let mut query = world.query_filtered::<
        (Entity, &CollidingEntities),
        Or<(Changed<CollidingEntities>, Added<CollidingEntities>)>,
    >();
    for (entity, colliding) in query.iter(world) {
        for other in colliding.iter() {
            let pair = if entity < *other {
                (entity, *other)
            } else {
                (*other, entity)
            };
            current.insert(pair);
        }
        changed_entities.insert(entity);
    }

    let began: Vec<(Entity, Entity)> = {
        let mut history = world
            .get_resource_mut::<PreviousCollisions>()
            .expect("PreviousCollisions resource must exist");
        let began = current.difference(&history.0).copied().collect();
        history
            .0
            .retain(|&(a, b)| !changed_entities.contains(&a) && !changed_entities.contains(&b));
        history.0.extend(current.drain());
        began
    };

    if began.is_empty() {
        return;
    }

    if let Some(server_vm) = world.remove_resource::<ServerScriptVM>() {
        server_vm.lua.set_app_data(WorldRef(world as *mut World));

        let mut callbacks = Vec::new();
        {
            let registry = server_vm.registry.lock().unwrap();
            for &(a, b) in &began {
                collect_signal_callbacks(
                    &server_vm.lua,
                    &registry,
                    (a, "Touched"),
                    |lua| {
                        lua.create_userdata(crate::scripting::userdata::instance::Instance {
                            entity: b,
                        })
                        .map(LuaValue::UserData)
                    },
                    &mut callbacks,
                );
                collect_signal_callbacks(
                    &server_vm.lua,
                    &registry,
                    (b, "Touched"),
                    |lua| {
                        lua.create_userdata(crate::scripting::userdata::instance::Instance {
                            entity: a,
                        })
                        .map(LuaValue::UserData)
                    },
                    &mut callbacks,
                );
            }
        }

        for (key, func, arg) in callbacks {
            spawn_and_run_callback(
                &server_vm.lua,
                &server_vm.scheduler,
                func,
                arg,
                &key,
                "Touched".to_string(),
            );
        }

        world.insert_resource(server_vm);
    }

    if let Some(client_vm) = world.remove_resource::<ClientScriptVM>() {
        client_vm.lua.set_app_data(WorldRef(world as *mut World));

        let mut callbacks = Vec::new();
        {
            let registry = client_vm.registry.lock().unwrap();
            for &(a, b) in &began {
                collect_signal_callbacks(
                    &client_vm.lua,
                    &registry,
                    (a, "Touched"),
                    |lua| {
                        lua.create_userdata(crate::scripting::userdata::instance::Instance {
                            entity: b,
                        })
                        .map(LuaValue::UserData)
                    },
                    &mut callbacks,
                );
                collect_signal_callbacks(
                    &client_vm.lua,
                    &registry,
                    (b, "Touched"),
                    |lua| {
                        lua.create_userdata(crate::scripting::userdata::instance::Instance {
                            entity: a,
                        })
                        .map(LuaValue::UserData)
                    },
                    &mut callbacks,
                );
            }
        }

        for (key, func, arg) in callbacks {
            spawn_and_run_callback(
                &client_vm.lua,
                &client_vm.scheduler,
                func,
                arg,
                &key,
                "Touched".to_string(),
            );
        }

        world.insert_resource(client_vm);
    }
}
