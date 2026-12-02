use super::helpers::hsv_to_rgb;
use crate::scripting::userdata::cframe::CFrame;
use crate::scripting::userdata::color3::Color3;
use crate::scripting::userdata::vector3::Vector3;
use bevy::prelude::*;
use mlua::prelude::*;
pub fn register_types(lua: &Lua) -> mlua::Result<()> {
    let vector3_class = lua.create_table()?;
    vector3_class.set(
        "new",
        lua.create_function(|_, (x, y, z): (f32, f32, f32)| Ok(Vector3(Vec3::new(x, y, z))))?,
    )?;
    lua.globals().set("Vector3", vector3_class)?;
    let color3_class = lua.create_table()?;
    color3_class.set(
        "new",
        lua.create_function(|_, (r, g, b): (f32, f32, f32)| {
            Ok(Color3(Color::Srgba(Srgba::new(r, g, b, 1.0))))
        })?,
    )?;
    color3_class.set(
        "fromRGB",
        lua.create_function(|_, (r, g, b): (f32, f32, f32)| {
            Ok(Color3(Color::Srgba(Srgba::new(
                r / 255.0,
                g / 255.0,
                b / 255.0,
                1.0,
            ))))
        })?,
    )?;
    color3_class.set(
        "fromHSV",
        lua.create_function(|_, (h, s, v): (f32, f32, f32)| {
            let (r, g, b) = hsv_to_rgb(h, s, v);
            Ok(Color3(Color::Srgba(Srgba::new(r, g, b, 1.0))))
        })?,
    )?;
    color3_class.set(
        "fromHex",
        lua.create_function(|_, hex: String| {
            let hex = hex.trim_start_matches('#');
            let value = u32::from_str_radix(hex, 16).map_err(|_| {
                mlua::Error::RuntimeError(format!("Color3.fromHex: invalid hex color '{}'", hex))
            })?;
            let r = ((value >> 16) & 0xFF) as f32 / 255.0;
            let g = ((value >> 8) & 0xFF) as f32 / 255.0;
            let b = (value & 0xFF) as f32 / 255.0;
            Ok(Color3(Color::Srgba(Srgba::new(r, g, b, 1.0))))
        })?,
    )?;
    lua.globals().set("Color3", color3_class)?;
    let cframe_class = lua.create_table()?;
    cframe_class.set(
        "new",
        lua.create_function(|lua, args: LuaMultiValue| {
            if args.is_empty() {
                return lua
                    .create_userdata(CFrame {
                        position: Vec3::ZERO,
                        rotation: Quat::IDENTITY,
                    })
                    .map(LuaValue::UserData);
            }
            if let Some(LuaValue::UserData(ud)) = args.get(0) {
                if let Ok(vector) = ud.borrow::<Vector3>() {
                    return lua
                        .create_userdata(CFrame {
                            position: vector.0,
                            rotation: Quat::IDENTITY,
                        })
                        .map(LuaValue::UserData);
                }
            }
            let (x, y, z): (f32, f32, f32) = match (args.get(0), args.get(1), args.get(2)) {
                (
                    Some(LuaValue::Number(x)),
                    Some(LuaValue::Number(y)),
                    Some(LuaValue::Number(z)),
                ) => (*x as f32, *y as f32, *z as f32),
                (
                    Some(LuaValue::Integer(x)),
                    Some(LuaValue::Integer(y)),
                    Some(LuaValue::Integer(z)),
                ) => (*x as f32, *y as f32, *z as f32),
                _ => {
                    return Err(mlua::Error::RuntimeError(
                        "CFrame.new expects (Vector3) or (x, y, z)".to_string(),
                    ));
                }
            };
            lua.create_userdata(CFrame {
                position: Vec3::new(x, y, z),
                rotation: Quat::IDENTITY,
            })
            .map(LuaValue::UserData)
        })?,
    )?;
    cframe_class.set(
        "angles",
        lua.create_function(|lua, (rx, ry, rz): (f32, f32, f32)| {
            lua.create_userdata(CFrame {
                position: Vec3::ZERO,
                rotation: Quat::from_euler(EulerRot::XYZ, rx, ry, rz),
            })
            .map(LuaValue::UserData)
        })?,
    )?;
    cframe_class.set(
        "lookAt",
        lua.create_function(|lua, (from, to): (LuaAnyUserData, LuaAnyUserData)| {
            let from = from.borrow::<Vector3>().map_err(|_| {
                mlua::Error::RuntimeError("CFrame.lookAt expects two Vector3s".to_string())
            })?;
            let to = to.borrow::<Vector3>().map_err(|_| {
                mlua::Error::RuntimeError("CFrame.lookAt expects two Vector3s".to_string())
            })?;
            let dir = (to.0 - from.0).normalize_or_zero();
            lua.create_userdata(CFrame {
                position: from.0,
                rotation: Quat::from_rotation_arc(Vec3::NEG_Z, dir),
            })
            .map(LuaValue::UserData)
        })?,
    )?;
    lua.globals().set("CFrame", cframe_class)?;
    Ok(())
}
