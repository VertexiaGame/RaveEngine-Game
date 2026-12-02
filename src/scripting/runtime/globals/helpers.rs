use crate::scripting::vm::sandbox::current_caller_frame;
use mlua::prelude::*;
pub(crate) fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (r + m, g + m, b + m)
}
pub(crate) fn lua_value_to_string(lua: &Lua, value: &LuaValue) -> String {
    match value {
        LuaValue::Nil => "nil".to_string(),
        LuaValue::String(s) => s.to_string_lossy(),
        _ => lua
            .globals()
            .get::<LuaFunction>("tostring")
            .and_then(|f| f.call::<LuaString>(value.clone()))
            .map(|s| s.to_string_lossy())
            .unwrap_or_else(|_| format!("{:?}", value)),
    }
}
pub(crate) fn caller_source(lua: &Lua) -> (String, Option<u32>) {
    current_caller_frame(lua)
}
