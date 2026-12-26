use super::{
    cframe::CFrame,
    instance::Instance,
    ray::Ray,
    raycast::{self, RaycastParams},
};
use crate::scripting::{plugin::player_life::CharacterLink, vm::server_vm::WorldRef};
use bevy::prelude::*;
use mlua::prelude::*;

const MAX_DISTANCE: f32 = 1000.0;
const DEFAULT_RAY: Ray = Ray {
    origin: Vec3::ZERO,
    direction: Vec3::NEG_Z,
};

#[derive(Resource, Default)]
pub(crate) struct CursorRay(pub Option<(Entity, Ray)>);

#[derive(Clone, Copy)]
pub(crate) struct Mouse(pub Entity);

impl Mouse {
    pub(crate) fn get(lua: &Lua, player: Entity) -> LuaResult<LuaAnyUserData> {
        if let Ok(mouse) = lua.named_registry_value::<LuaAnyUserData>("Player.Mouse")
            && mouse.borrow::<Self>().is_ok_and(|mouse| mouse.0 == player)
        {
            return Ok(mouse);
        }
        let mouse = lua.create_userdata(Self(player))?;
        lua.set_named_registry_value("Player.Mouse", mouse.clone())?;
        Ok(mouse)
    }

    fn ray(self, world: &World) -> Option<Ray> {
        world
            .get_resource::<CursorRay>()
            .and_then(|sample| sample.0)
            .filter(|(player, _)| *player == self.0)
            .map(|(_, ray)| ray)
    }
}

#[derive(Default)]
struct TargetFilter(Option<Instance>);

impl LuaUserData for Mouse {
    fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("UnitRay", |lua, mouse| {
            let world = lua.app_data_ref::<WorldRef>().unwrap();
            Ok(mouse.ray(unsafe { &*world.0 }).unwrap_or(DEFAULT_RAY))
        });
        fields.add_field_method_get("TargetFilter", |lua, _| {
            Ok(lua
                .app_data_ref::<TargetFilter>()
                .and_then(|filter| filter.0))
        });
        fields.add_field_method_set("TargetFilter", |lua, _, value: Option<LuaAnyUserData>| {
            let instance = value
                .map(|value| Ok::<_, LuaError>(*value.borrow::<Instance>()?))
                .transpose()?;
            lua.set_app_data(TargetFilter(instance));
            Ok(())
        });
    }

    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_meta_method(LuaMetaMethod::Eq, |_, mouse, other: LuaAnyUserData| {
            Ok(other
                .borrow::<Mouse>()
                .is_ok_and(|other| other.0 == mouse.0))
        });
        methods.add_meta_method(LuaMetaMethod::Index, |lua, mouse, key: String| {
            if !matches!(key.as_str(), "Hit" | "Target") {
                return Ok(LuaValue::Nil);
            }
            let world_ref = lua.app_data_ref::<WorldRef>().unwrap();
            let world = unsafe { &mut *world_ref.0 };
            let sample = mouse.ray(world);
            let ray = sample.unwrap_or(DEFAULT_RAY);
            let mut params = RaycastParams::default();
            if let Some(link) = world.get::<CharacterLink>(mouse.0) {
                params.instances.push(link.model);
            }
            if let Some(filter) = lua
                .app_data_ref::<TargetFilter>()
                .and_then(|filter| filter.0)
            {
                params.instances.push(filter.entity);
            }
            let hit = sample.and_then(|ray| {
                raycast::query(world, ray.origin, ray.direction * MAX_DISTANCE, &params)
            });
            if key == "Target" {
                return hit.map(|hit| hit.instance).into_lua(lua);
            }
            CFrame {
                position: hit.map_or(ray.origin + ray.direction * MAX_DISTANCE, |hit| {
                    hit.position
                }),
                rotation: Quat::from_rotation_arc(Vec3::NEG_Z, ray.direction),
            }
            .into_lua(lua)
        });
    }
}
