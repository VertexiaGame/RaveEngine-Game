use bevy::prelude::*;
use mlua::prelude::*;
use std::sync::Arc;
use crate::scripting::vm::scheduler::ScriptRegistryRef;

pub struct RBXScriptSignal {
    pub name: &'static str,
    pub entity: Entity,
}

impl LuaUserData for RBXScriptSignal {
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("Connect", |lua, this, callback: LuaFunction| {
            let registry_ref = lua.app_data_ref::<ScriptRegistryRef>().unwrap();
            let mut registry = registry_ref.0.lock().unwrap();
            let connections = registry
                .connections
                .entry((this.entity, this.name))
                .or_default();
            if connections.len() >= crate::scripting::vm::sandbox::MAX_CONNECTIONS_PER_ENTITY {
                return Err(mlua::Error::RuntimeError(format!(
                    "too many {} connections on this instance (limit {})",
                    this.name,
                    crate::scripting::vm::sandbox::MAX_CONNECTIONS_PER_ENTITY
                )));
            }
            let key = Arc::new(lua.create_registry_value(callback)?);
            connections.push(key.clone());

            let conn_table = lua.create_table()?;
            let entity = this.entity;
            let name = this.name;
            let registry_ref_clone = (*registry_ref).clone();
            let mut owned_key = Some(key);
            conn_table.set(
                "Disconnect",
                lua.create_function_mut(move |lua, _: ()| {
                    let mut registry = registry_ref_clone.0.lock().unwrap();
                    let mut to_remove = None;
                    if let Some(conns) = registry.connections.get_mut(&(entity, name)) {
                        conns.retain(|k| !Arc::ptr_eq(k, owned_key.as_ref().unwrap()));
                        if conns.is_empty() {
                            registry.connections.remove(&(entity, name));
                        }
                    }
                    if let Some(k) = owned_key.take() {
                        match Arc::try_unwrap(k) {
                            Ok(orphaned) => to_remove = Some(orphaned),
                            Err(arc) => owned_key = Some(arc),
                        }
                    }
                    drop(registry);
                    if let Some(orphaned) = to_remove {
                        let _ = lua.remove_registry_value(orphaned);
                    }
                    Ok(())
                })?,
            )?;
            Ok(conn_table)
        });
    }
}
