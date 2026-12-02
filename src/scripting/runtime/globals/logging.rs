use super::helpers::{caller_source, lua_value_to_string};
use crate::scripting::vm::sandbox::try_print;
use bevy::prelude::*;
use mlua::prelude::*;
pub fn register_logging(lua: &Lua) -> mlua::Result<()> {
    let print_fn = lua.create_function(|lua, args: LuaMultiValue| {
        if !try_print(lua) {
            return Ok(());
        }
        let parts: Vec<String> = args.iter().map(|v| lua_value_to_string(lua, v)).collect();
        let message = parts.join("\t");
        info!("LUA_PRINT: {}", message);
        let (source, line) = caller_source(lua);
        crate::scripting::output::push(
            crate::scripting::output::OutputLevel::Info,
            &source,
            line,
            message,
            None,
        );
        Ok(())
    })?;
    lua.globals().set("print", print_fn)?;
    let warn_fn = lua.create_function(|lua, args: LuaMultiValue| {
        if !try_print(lua) {
            return Ok(());
        }
        let parts: Vec<String> = args.iter().map(|v| lua_value_to_string(lua, v)).collect();
        let message = parts.join("\t");
        warn!("LUA_WARN: {}", message);
        let (source, line) = caller_source(lua);
        crate::scripting::output::push(
            crate::scripting::output::OutputLevel::Warn,
            &source,
            line,
            message,
            None,
        );
        Ok(())
    })?;
    lua.globals().set("warn", warn_fn)?;
    Ok(())
}
