use bevy::prelude::*;
use mlua::prelude::*;
use super::core::Instance;
use super::signals::RBXScriptSignal;

pub(crate) fn try_get_event(
    lua: &Lua,
    this: &Instance,
    world: &mut World,
    key: &str,
) -> Option<LuaResult<LuaValue>> {
    if world.get::<crate::scripting::ecs::RemoteEvent>(this.entity).is_some() {
        return crate::scripting::remote_event::member(lua, this.entity, key);
    }
    match key {
        "Equipped" | "Unequipped" | "Activated" if world.get::<crate::common::game::tools::Tool>(this.entity).is_some() => {
            let name = match key { "Equipped" => "Equipped", "Unequipped" => "Unequipped", _ => "Activated" };
            Some(lua.create_userdata(RBXScriptSignal { name, entity: this.entity }).map(LuaValue::UserData))
        }
        "Touched" => Some(
            (|| -> LuaResult<LuaValue> {
                lua.create_userdata(RBXScriptSignal {
                    name: "Touched",
                    entity: this.entity,
                })
                .map(LuaValue::UserData)
            })(),
        ),
        "Play" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, _: LuaMultiValue| {
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &mut *world_ref.0 };
                        if let Some(mut sound) = world
                            .get_mut::<crate::common::game::assets::components::Sound>(entity)
                        {
                            sound.playing = true;
                        }
                        Ok(())
                    },
                )?))
            })(),
        ),
        "Stop" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, _: LuaMultiValue| {
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &mut *world_ref.0 };
                        if let Some(mut sound) = world
                            .get_mut::<crate::common::game::assets::components::Sound>(entity)
                        {
                            sound.playing = false;
                        }
                        Ok(())
                    },
                )?))
            })(),
        ),
        _ => None,
    }
}
