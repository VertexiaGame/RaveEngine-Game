use crate::scripting::userdata::instance::{Instance, find_service_entity};
use crate::scripting::vm::server_vm::WorldRef;
use mlua::prelude::*;

#[derive(Clone, Copy)]
pub struct StarterPackService;

impl LuaUserData for StarterPackService {
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(LuaMetaMethod::Eq, |_, _, other: LuaAnyUserData| {
            Ok(other.is::<Self>())
        });
        methods.add_meta_method(LuaMetaMethod::Index, |lua, _, key: LuaString| {
            if matches!(key.to_str()?.as_ref(), "Name" | "ClassName") {
                return Ok(LuaValue::String(lua.create_string("StarterPack")?));
            }
            let entity = {
                let world = lua
                    .app_data_ref::<WorldRef>()
                    .ok_or_else(|| LuaError::runtime("Instance world is unavailable"))?;
                find_service_entity(unsafe { &*world.0 }, "StarterPack")
            };
            if let Some(entity) = entity {
                let instance = lua.create_userdata(Instance { entity })?;
                let index: LuaFunction = instance.metatable()?.get("__index")?;
                index.call((instance, key))
            } else {
                Ok(LuaValue::Nil)
            }
        });
    }
}
