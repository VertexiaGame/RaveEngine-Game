use super::signals::RBXScriptSignal;
use crate::common::game::detectors::{ClickDetector, DragFrame, DragStyle, ResponseStyle};
use crate::scripting::userdata::{cframe::CFrame, vector3::Vector3};
use bevy::prelude::*;
use mlua::prelude::*;

crate::scripting::binding_names!(FIELDS {
    DISTANCE = "MaxActivationDistance",
    CURSOR = "CursorIcon",
    ENABLED = "Enabled",
    LOCAL = "RunLocally",
    STYLE = "DragStyle",
    RESPONSE = "ResponseStyle",
    AXIS = "Axis",
    MIN = "MinDragTranslation",
    MAX = "MaxDragTranslation",
    FRAME = "DragFrame",
    pub(crate) CLICK = "MouseClick",
    pub(crate) RIGHT_CLICK = "RightMouseClick",
    pub(crate) ENTER = "MouseHoverEnter",
    pub(crate) LEAVE = "MouseHoverLeave",
    pub(crate) START = "DragStart",
    pub(crate) CONTINUE = "DragContinue",
    pub(crate) END = "DragEnd",
});

const DRAG_STYLE: &str = "DragDetectorDragStyle";
const RESPONSE_STYLE: &str = "DragDetectorResponseStyle";

pub(crate) fn register_enum(
    lua: &Lua,
    enums: &LuaTable,
    name: &str,
    items: impl IntoIterator<Item = (impl AsRef<str>, i32)>,
) -> LuaResult<()> {
    let members = lua.create_table()?;
    for (name, value) in items {
        let name = name.as_ref();
        let item = lua.create_table()?;
        item.set("Name", name)?;
        item.set("Value", value)?;
        item.set_readonly(true);
        members.set(name, item)?;
    }
    members.set_readonly(true);
    enums.set(name, members)
}

pub(crate) fn register_enums(lua: &Lua, enums: &LuaTable) -> LuaResult<()> {
    register_enum(
        lua,
        enums,
        DRAG_STYLE,
        DragStyle::ITEMS.map(|style| (format!("{style:?}"), style as i32)),
    )?;
    register_enum(
        lua,
        enums,
        RESPONSE_STYLE,
        ResponseStyle::ITEMS.map(|style| (format!("{style:?}"), style as i32)),
    )
}

fn enum_value(lua: &Lua, group: &str, name: String) -> LuaResult<LuaTable> {
    lua.globals()
        .get::<LuaTable>("Enum")?
        .get::<LuaTable>(group)?
        .get(name)
}

fn parse_enum<T: Copy + std::fmt::Debug>(
    lua: &Lua,
    value: &LuaValue,
    group: &str,
    items: &[T],
) -> LuaResult<T> {
    let LuaValue::Table(item) = value else {
        return Err(LuaError::runtime(format!("Expected Enum.{group}")));
    };
    for &candidate in items {
        if *item == enum_value(lua, group, format!("{candidate:?}"))? {
            return Ok(candidate);
        }
    }
    Err(LuaError::runtime(format!("Expected Enum.{group}")))
}

pub(super) fn get(
    lua: &Lua,
    world: &World,
    entity: Entity,
    key: &str,
) -> Option<LuaResult<LuaValue>> {
    let detector = world.get::<ClickDetector>(entity)?;
    let event = match key {
        CLICK | "mouseClick" => CLICK,
        RIGHT_CLICK => RIGHT_CLICK,
        ENTER => ENTER,
        LEAVE => LEAVE,
        START if detector.drag.is_some() => START,
        CONTINUE if detector.drag.is_some() => CONTINUE,
        END if detector.drag.is_some() => END,
        _ => "",
    };
    if !event.is_empty() {
        return Some(
            RBXScriptSignal {
                name: event,
                entity,
            }
            .into_lua(lua),
        );
    }
    let drag = detector.drag.as_ref();
    Some(match key {
        DISTANCE => detector.distance.into_lua(lua),
        CURSOR => detector.cursor.as_str().into_lua(lua),
        ENABLED => drag?.enabled.into_lua(lua),
        LOCAL => drag?.locally.into_lua(lua),
        STYLE => enum_value(lua, DRAG_STYLE, format!("{:?}", drag?.style)).map(LuaValue::Table),
        RESPONSE => {
            enum_value(lua, RESPONSE_STYLE, format!("{:?}", drag?.response)).map(LuaValue::Table)
        }
        AXIS => Vector3(drag?.axis).into_lua(lua),
        MIN => Vector3(drag?.min_translation).into_lua(lua),
        MAX => Vector3(drag?.max_translation).into_lua(lua),
        FRAME => {
            drag?;
            let frame = world.get::<DragFrame>(entity).copied().unwrap_or_default();
            CFrame {
                position: frame.translation / 0.28,
                rotation: frame.rotation,
            }
            .into_lua(lua)
        }
        _ => return None,
    })
}

pub(super) fn set(
    lua: &Lua,
    world: &mut World,
    entity: Entity,
    key: &str,
    value: &LuaValue,
) -> Option<LuaResult<()>> {
    let mut detector = world.get_mut::<ClickDetector>(entity)?;
    match key {
        DISTANCE => {
            return Some(finite(lua, value).map(|distance| detector.distance = distance.max(0.0)));
        }
        CURSOR => {
            return Some(
                String::from_lua(value.clone(), lua).map(|cursor| detector.cursor = cursor),
            );
        }
        _ => {}
    }
    let drag = detector.drag.as_mut()?;
    Some(match key {
        ENABLED => lua_bool(value).map(|enabled| drag.enabled = enabled),
        LOCAL => lua_bool(value).map(|locally| drag.locally = locally),
        STYLE => {
            parse_enum(lua, value, DRAG_STYLE, &DragStyle::ITEMS).map(|style| drag.style = style)
        }
        RESPONSE => parse_enum(lua, value, RESPONSE_STYLE, &ResponseStyle::ITEMS)
            .map(|response| drag.response = response),
        AXIS => lua_vector(value).and_then(|axis| {
            drag.axis = axis
                .try_normalize()
                .ok_or_else(|| LuaError::runtime("Axis must be nonzero"))?;
            Ok(())
        }),
        MIN => lua_vector(value).map(|limit| drag.min_translation = limit),
        MAX => lua_vector(value).map(|limit| drag.max_translation = limit),
        FRAME => Err(LuaError::runtime("DragFrame is read-only")),
        _ => return None,
    })
}

fn finite(lua: &Lua, value: &LuaValue) -> LuaResult<f32> {
    let value = f32::from_lua(value.clone(), lua)?;
    value
        .is_finite()
        .then_some(value)
        .ok_or_else(|| LuaError::runtime("Expected a finite number"))
}

fn lua_bool(value: &LuaValue) -> LuaResult<bool> {
    match value {
        LuaValue::Boolean(value) => Ok(*value),
        _ => Err(LuaError::runtime("Expected a boolean")),
    }
}

fn lua_vector(value: &LuaValue) -> LuaResult<Vec3> {
    if let LuaValue::UserData(value) = value {
        let vector = value.borrow::<Vector3>()?.0;
        if vector.is_finite() {
            return Ok(vector);
        }
    }
    Err(LuaError::runtime("Expected a finite Vector3"))
}
