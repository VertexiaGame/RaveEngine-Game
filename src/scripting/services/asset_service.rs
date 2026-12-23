use crate::common::game::assets::components::{Image, Mesh, Sound};
use crate::scripting::userdata::instance::{Instance, hierarchy::detach};
use crate::scripting::vm::{sandbox::try_spawn_entity, server_vm::WorldRef};
use bevy::prelude::*;
use lightyear::prelude::Replicate;
use crate::scripting::userdata::instance::properties::{CLASS_NAME, NAME};
use mlua::prelude::*;

#[derive(Clone, Copy)]
pub struct AssetService;

crate::scripting::binding_names!(METHODS {
    GET_ASSET = "GetAsset",
    GET_MESH = "GetMesh",
    GET_SOUND = "GetSound",
});

impl LuaUserData for AssetService {
    fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
        use crate::scripting::userdata::{instance::properties::INSTANCE_FIELDS, members};
        members::register(fields, [INSTANCE_FIELDS], [METHODS]);
    }

    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(LuaMetaMethod::Eq, |_, _, other: LuaAnyUserData| {
            Ok(other.is::<AssetService>())
        });

        methods.add_meta_method(
            LuaMetaMethod::Index,
            |lua, _, key: mlua::LuaString| match key.to_str()?.as_ref() {
                CLASS_NAME | NAME => Ok(LuaValue::String(lua.create_string("AssetService")?)),
                _ => Ok(LuaValue::Nil),
            },
        );

        methods.add_method(GET_ASSET, |lua, _, asset_id: u32| {
            create_asset(
                lua,
                "Image",
                Image {
                    asset_id,
                    ..default()
                },
            )
        });

        methods.add_method(GET_MESH, |lua, _, asset_id: u32| {
            create_asset(
                lua,
                "Mesh",
                Mesh {
                    asset_id,
                    ..default()
                },
            )
        });

        methods.add_method(GET_SOUND, |lua, _, asset_id: u32| {
            create_asset(
                lua,
                "Sound",
                Sound {
                    asset_id,
                    ..default()
                },
            )
        });
    }
}

fn create_asset(lua: &Lua, name: &'static str, asset: impl Component) -> LuaResult<LuaAnyUserData> {
    let world_ref = lua
        .app_data_ref::<WorldRef>()
        .ok_or_else(|| LuaError::runtime("Instance world is unavailable"))?;
    try_spawn_entity(lua)?;
    let world = unsafe { &mut *world_ref.0 };
    let mut entity = world.spawn_empty();
    let handle = match lua.create_userdata(Instance {
        entity: entity.id(),
    }) {
        Ok(handle) => handle,
        Err(error) => {
            entity.despawn();
            return Err(error);
        }
    };
    entity.insert((Name::new(name), Transform::default(), asset));
    detach(entity, Some(Replicate::default()));
    Ok(handle)
}
