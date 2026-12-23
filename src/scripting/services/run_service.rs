use crate::scripting::userdata::instance::RBXScriptSignal;
use bevy::prelude::*;
use crate::scripting::userdata::instance::properties::{CLASS_NAME, NAME};
use mlua::prelude::*;

#[derive(Clone, Copy)]
pub struct RunService;

crate::scripting::binding_names!(FIELDS {
    HEARTBEAT = "Heartbeat",
    STEPPED = "Stepped",
});

impl LuaUserData for RunService {
    crate::scripting::userdata::members::instance_members!(FIELDS, &[]);

    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(LuaMetaMethod::Eq, |_, _, other: LuaAnyUserData| {
            Ok(other.is::<RunService>())
        });

        methods.add_meta_method(LuaMetaMethod::Index, |lua, _, key: mlua::LuaString| {
            let world_ref = lua
                .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                .unwrap();
            let world = unsafe { &*world_ref.0 };

            match key.to_str()?.as_ref() {
                CLASS_NAME | NAME => Ok(LuaValue::String(lua.create_string("RunService")?)),
                HEARTBEAT => {
                    let entity = crate::scripting::userdata::instance::find_service_entity(
                        world,
                        "Workspace",
                    )
                    .unwrap_or(Entity::PLACEHOLDER);
                    lua.create_userdata(RBXScriptSignal {
                        name: HEARTBEAT,
                        entity,
                    })
                    .map(LuaValue::UserData)
                }
                STEPPED => {
                    let entity = crate::scripting::userdata::instance::find_service_entity(
                        world,
                        "Workspace",
                    )
                    .unwrap_or(Entity::PLACEHOLDER);
                    lua.create_userdata(RBXScriptSignal {
                        name: STEPPED,
                        entity,
                    })
                    .map(LuaValue::UserData)
                }
                _ => {
                    if let Some(run_entity) =
                        crate::scripting::userdata::instance::find_service_entity(
                            world,
                            "Workspace",
                        )
                    {
                        let instance =
                            crate::scripting::userdata::instance::Instance { entity: run_entity };
                        let instance_userdata = lua.create_userdata(instance)?;
                        let metatable: LuaUserDataMetatable = instance_userdata.metatable()?;
                        let index_fn: LuaFunction = metatable.get("__index")?;
                        index_fn.call::<LuaValue>((instance_userdata, key))
                    } else {
                        Ok(LuaValue::Nil)
                    }
                }
            }
        });
    }
}
