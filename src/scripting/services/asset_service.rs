use crate::common::game::assets::components::{Image, Mesh, Sound};
use crate::scripting::userdata::instance::{Instance, hierarchy::detach};
use crate::scripting::vm::{sandbox::try_spawn_entity, server_vm::WorldRef};
use bevy::prelude::*;
use lightyear::prelude::Replicate;
use mlua::prelude::*;

#[derive(Clone, Copy)]
pub struct AssetService;

impl LuaUserData for AssetService {
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(LuaMetaMethod::Eq, |_, _, other: LuaAnyUserData| {
            Ok(other.is::<AssetService>())
        });

        methods.add_meta_method(
            LuaMetaMethod::Index,
            |lua, _, key: mlua::LuaString| match key.to_str()?.as_ref() {
                "ClassName" | "Name" => Ok(LuaValue::String(lua.create_string("AssetService")?)),
                _ => Ok(LuaValue::Nil),
            },
        );

        methods.add_method("GetAsset", |lua, _, asset_id: u32| {
            create_asset(
                lua,
                "Image",
                Image {
                    asset_id,
                    ..default()
                },
            )
        });

        methods.add_method("GetMesh", |lua, _, asset_id: u32| {
            create_asset(
                lua,
                "Mesh",
                Mesh {
                    asset_id,
                    ..default()
                },
            )
        });

        methods.add_method("GetSound", |lua, _, asset_id: u32| {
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
