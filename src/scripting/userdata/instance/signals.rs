use crate::scripting::vm::{scheduler::ScriptRegistryRef, server_vm::WorldRef};
use bevy::prelude::*;
use mlua::prelude::*;
use std::sync::Arc;

pub struct RBXScriptSignal {
    pub name: &'static str,
    pub entity: Entity,
}

impl LuaUserData for RBXScriptSignal {
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("Connect", |lua, this, callback: LuaFunction| {
            let entity = this.entity;
            let name = this.name;
            if entity != Entity::PLACEHOLDER {
                let world_ref = lua
                    .app_data_ref::<WorldRef>()
                    .ok_or_else(|| LuaError::runtime("Instance world is unavailable"))?;
                let world = unsafe { &*world_ref.0 };
                if world.get_entity(entity).is_err() {
                    return Err(LuaError::runtime("Signal's instance has been destroyed"));
                }
            }

            let registry_ref = lua.app_data_ref::<ScriptRegistryRef>().unwrap();
            let registry_for_disconnect = registry_ref.0.clone();
            let mut registry = registry_ref.0.lock().unwrap();
            if registry
                .connections
                .get(&(entity, name))
                .is_some_and(|connections| {
                    connections.len() >= crate::scripting::vm::sandbox::MAX_CONNECTIONS_PER_ENTITY
                })
            {
                return Err(LuaError::runtime(format!(
                    "too many {name} connections on this instance (limit {})",
                    crate::scripting::vm::sandbox::MAX_CONNECTIONS_PER_ENTITY
                )));
            }

            let conn_table = lua.create_table()?;
            let key = Arc::new(lua.create_registry_value(callback)?);
            let weak_key = Arc::downgrade(&key);
            conn_table.raw_set(
                "Disconnect",
                lua.create_function(move |lua, _: ()| {
                    let Some(key) = weak_key.upgrade() else {
                        return Ok(());
                    };
                    let mut registry = registry_for_disconnect.lock().unwrap();
                    if let Some(connections) = registry.connections.get_mut(&(entity, name)) {
                        connections.retain(|candidate| !Arc::ptr_eq(candidate, &key));
                        if connections.is_empty() {
                            registry.connections.remove(&(entity, name));
                        }
                    }
                    drop(registry);
                    if let Ok(key) = Arc::try_unwrap(key) {
                        lua.remove_registry_value(key)?;
                    }
                    Ok(())
                })?,
            )?;
            registry
                .connections
                .entry((entity, name))
                .or_default()
                .push(key);
            Ok(conn_table)
        });
    }
}
