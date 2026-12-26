use super::{
    instance::{Instance, hierarchy::parent_of},
    vector3::Vector3,
};
use crate::scripting::{
    ecs::{DetachedInstance, WorkspaceRoot},
    plugin::player_life::CharacterLink,
};
use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::{ecs::system::SystemState, prelude::*};
use mlua::prelude::*;

pub(crate) const STUD: f32 = 0.28;

#[derive(Resource, Default)]
pub(crate) struct RaycastQuery(Option<SystemState<SpatialQuery<'static, 'static>>>);

pub(crate) fn query(
    world: &mut World,
    origin: Vec3,
    direction: Vec3,
    params: &RaycastParams,
) -> Option<RaycastResult> {
    world
        .try_resource_scope(|world, mut state: Mut<RaycastQuery>| {
            let spatial = state.0.get_or_insert_with(|| SystemState::new(world));
            cast(world, spatial, origin, direction, params)
        })
        .flatten()
}

#[derive(Clone, Default)]
pub(crate) struct RaycastParams {
    pub instances: Vec<Entity>,
    include: bool,
}

impl LuaUserData for RaycastParams {
    fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("FilterDescendantsInstances", |lua, params| {
            lua.create_sequence_from(params.instances.iter().map(|&entity| Instance { entity }))
        });
        fields.add_field_method_set("FilterDescendantsInstances", |_, params, list: LuaTable| {
            params.instances = list
                .sequence_values::<LuaAnyUserData>()
                .map(|value| Ok(value?.borrow::<Instance>()?.entity))
                .collect::<LuaResult<_>>()?;
            Ok(())
        });
        fields.add_field_method_get("FilterType", |lua, params| {
            filter_type(lua, if params.include { "Include" } else { "Exclude" })
        });
        fields.add_field_method_set("FilterType", |lua, params, value: LuaTable| {
            params.include = if value == filter_type(lua, "Include")? {
                true
            } else if value == filter_type(lua, "Exclude")? {
                false
            } else {
                return Err(LuaError::runtime("Expected Enum.RaycastFilterType"));
            };
            Ok(())
        });
    }
}

fn filter_type(lua: &Lua, name: &str) -> LuaResult<LuaTable> {
    lua.globals()
        .get::<LuaTable>("Enum")?
        .get::<LuaTable>("RaycastFilterType")?
        .get(name)
}

pub(crate) struct RaycastResult {
    pub instance: Instance,
    pub position: Vec3,
    normal: Vec3,
    distance: f32,
}

impl LuaUserData for RaycastResult {
    fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("Instance", |_, result| Ok(result.instance));
        fields.add_field_method_get("Position", |_, result| Ok(Vector3(result.position)));
        fields.add_field_method_get("Normal", |_, result| Ok(Vector3(result.normal)));
        fields.add_field_method_get("Distance", |_, result| Ok(result.distance));
    }
}

fn cast(
    world: &World,
    spatial: &mut SystemState<SpatialQuery>,
    origin: Vec3,
    direction: Vec3,
    params: &RaycastParams,
) -> Option<RaycastResult> {
    if !origin.is_finite() || !direction.length().is_finite() {
        return None;
    }
    let distance = direction.length();
    let unit = Dir3::new(direction).ok()?;
    let instance_of = |entity| {
        world
            .get::<CharacterLink>(entity)
            .map_or(entity, |link| link.root_part)
    };
    let hit = spatial.get(world).ok()?.cast_ray_predicate(
        origin * STUD,
        unit,
        distance * STUD,
        true,
        &SpatialQueryFilter::default(),
        &|collider| {
            let entity = instance_of(collider);
            let ancestors = || std::iter::successors(Some(entity), |&part| parent_of(world, part));
            ancestors().all(|part| world.get::<DetachedInstance>(part).is_none())
                && ancestors().any(|part| world.get::<WorkspaceRoot>(part).is_some())
                && ancestors().any(|part| params.instances.contains(&part)) == params.include
        },
    )?;
    let distance = hit.distance / STUD;
    Some(RaycastResult {
        instance: Instance {
            entity: instance_of(hit.entity),
        },
        position: origin + *unit * distance,
        normal: hit.normal,
        distance,
    })
}

pub(crate) fn register(lua: &Lua) -> LuaResult<()> {
    let class = lua.create_table()?;
    class.set(
        "new",
        lua.create_function(|_, ()| Ok(RaycastParams::default()))?,
    )?;
    lua.globals().set("RaycastParams", class)
}
