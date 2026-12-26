use crate::{
    common::net::{components::Player, messages::GameChannel},
    scripting::{
        ecs::{DetachedInstance, RemoteEvent},
        plugin::player_life::dispatch_args,
        userdata::{
            instance::{Instance, RBXScriptSignal},
            vector3::Vector3,
        },
        vm::{client_vm::ClientScriptContext, server_vm::WorldRef},
    },
    server::ClientPlayerMap,
};
use bevy::{
    ecs::entity::{EntityMapper, MapEntities},
    prelude::*,
};
use lightyear::prelude::*;
use mlua::prelude::*;
use serde::{Deserialize, Serialize};

const MAX_ARGUMENTS: usize = 16;
const MAX_STRING_BYTES: usize = 512;

#[derive(Clone, Debug, Serialize, Deserialize)]
enum Argument {
    Nil,
    Boolean(bool),
    Integer(i64),
    Number(f64),
    String(Vec<u8>),
    Vector(Vec3),
}

impl Argument {
    fn encode(value: LuaValue) -> LuaResult<Self> {
        match value {
            LuaValue::Nil => Ok(Self::Nil),
            LuaValue::Boolean(value) => Ok(Self::Boolean(value)),
            LuaValue::Integer(value) => Ok(Self::Integer(value)),
            LuaValue::Number(value) => Ok(Self::Number(value)),
            LuaValue::String(value) if value.as_bytes().len() <= MAX_STRING_BYTES => {
                Ok(Self::String(value.as_bytes().to_vec()))
            }
            LuaValue::UserData(value) if value.is::<Vector3>() => {
                Ok(Self::Vector(value.borrow::<Vector3>()?.0))
            }
            _ => Err(LuaError::runtime("Unsupported RemoteEvent argument")),
        }
    }

    fn decode(&self, lua: &Lua) -> LuaResult<LuaValue> {
        Ok(match self {
            Self::Nil => LuaValue::Nil,
            Self::Boolean(value) => LuaValue::Boolean(*value),
            Self::Integer(value) => LuaValue::Integer(*value),
            Self::Number(value) => LuaValue::Number(*value),
            Self::String(value) => LuaValue::String(lua.create_string(value)?),
            Self::Vector(value) => Vector3(*value).into_lua(lua)?,
        })
    }
}

#[derive(Message, Clone, Debug, Serialize, Deserialize)]
pub(crate) struct RemoteEventRequest {
    event: Entity,
    arguments: Vec<Argument>,
}

impl MapEntities for RemoteEventRequest {
    fn map_entities<M: EntityMapper>(&mut self, mapper: &mut M) {
        self.event = mapper.get_mapped(self.event);
    }
}

fn fire_server(lua: &Lua, (remote, args): (LuaAnyUserData, LuaMultiValue)) -> LuaResult<()> {
    if lua.app_data_ref::<ClientScriptContext>().is_none() {
        return Err(LuaError::runtime("FireServer requires a LocalScript"));
    }
    let entity = remote.borrow::<Instance>()?.entity;
    let world_ref = lua.app_data_ref::<WorldRef>().unwrap();
    let world = unsafe { &mut *world_ref.0 };
    if world.get::<RemoteEvent>(entity).is_none() || world.get::<Replicated>(entity).is_none() {
        return Err(LuaError::runtime(
            "FireServer requires a replicated RemoteEvent",
        ));
    }
    if args.len() > MAX_ARGUMENTS {
        return Err(LuaError::runtime("Too many RemoteEvent arguments"));
    }
    let arguments = args
        .into_iter()
        .map(Argument::encode)
        .collect::<LuaResult<_>>()?;
    let mut connections =
        world.query_filtered::<&mut MessageSender<RemoteEventRequest>, With<Connected>>();
    let Some(mut sender) = connections.iter_mut(world).next() else {
        return Err(LuaError::runtime("FireServer requires a server connection"));
    };
    sender.send::<GameChannel>(RemoteEventRequest {
        event: entity,
        arguments,
    });
    Ok(())
}

pub(crate) fn member(lua: &Lua, entity: Entity, key: &str) -> Option<LuaResult<LuaValue>> {
    match key {
        "FireServer" => Some(lua.create_function(fire_server).map(LuaValue::Function)),
        "OnServerEvent" if lua.app_data_ref::<ClientScriptContext>().is_none() => Some(
            lua.create_userdata(RBXScriptSignal {
                name: "OnServerEvent",
                entity,
            })
            .map(LuaValue::UserData),
        ),
        _ => None,
    }
}

pub(crate) fn receive(world: &mut World) {
    let mut connections = world
        .query_filtered::<(&RemoteId, &mut MessageReceiver<RemoteEventRequest>), With<Connected>>();
    let mut requests = Vec::new();
    for (remote, mut receiver) in connections.iter_mut(world) {
        requests.extend(
            receiver
                .receive()
                .map(|request| (remote.0.to_bits(), request)),
        );
    }
    for (remote, request) in requests {
        let Some(&player) = world.resource::<ClientPlayerMap>().0.get(&remote) else {
            continue;
        };
        if world.get::<Player>(player).is_none()
            || world.get::<RemoteEvent>(request.event).is_none()
            || world.get::<Replicate>(request.event).is_none()
            || world.get::<DetachedInstance>(request.event).is_some()
            || request.arguments.len() > MAX_ARGUMENTS
            || request
                .arguments
                .iter()
                .any(|arg| matches!(arg, Argument::String(value) if value.len() > MAX_STRING_BYTES))
        {
            continue;
        }
        dispatch_args(world, request.event, "OnServerEvent", |lua| {
            let mut args = LuaMultiValue::with_capacity(request.arguments.len() + 1);
            args.push_back(Instance { entity: player }.into_lua(lua)?);
            for argument in &request.arguments {
                args.push_back(argument.decode(lua)?);
            }
            Ok(args)
        });
    }
}
