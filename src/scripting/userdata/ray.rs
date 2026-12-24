use super::vector3::Vector3;
use bevy::prelude::*;
use mlua::prelude::*;

#[derive(Clone, Copy)]
pub(crate) struct Ray {
    pub origin: Vec3,
    pub direction: Vec3,
}

impl LuaUserData for Ray {
    fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("Origin", |_, ray| Ok(Vector3(ray.origin)));
        fields.add_field_method_get("Direction", |_, ray| Ok(Vector3(ray.direction)));
        fields.add_field_method_get("Unit", |_, ray| {
            Ok(Self {
                direction: ray.direction.normalize_or_zero(),
                ..*ray
            })
        });
    }
}

pub(crate) fn register(lua: &Lua) -> LuaResult<()> {
    let class = lua.create_table()?;
    class.set(
        "new",
        lua.create_function(|_, (origin, direction): (LuaAnyUserData, LuaAnyUserData)| {
            Ok(Ray {
                origin: origin.borrow::<Vector3>()?.0,
                direction: direction.borrow::<Vector3>()?.0,
            })
        })?,
    )?;
    lua.globals().set("Ray", class)
}
