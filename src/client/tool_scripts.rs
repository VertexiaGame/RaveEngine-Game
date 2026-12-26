use super::LocalPlayer;
use crate::{
    common::{
        game::tools::{Backpack, EquippedTool, Tool},
        net::{
            messages::{ActivateToolRequest, GameChannel},
            player_life::PlayerLife,
            tool_loadout::ToolLoadout,
        },
    },
    scripting::{
        ecs::{DetachedInstance, LocalScript, ModuleScript},
        plugin::player_life::{CharacterLink, dispatch_args},
        userdata::mouse::Mouse,
    },
};
use bevy::prelude::*;
use lightyear::prelude::*;

#[derive(Resource, Default)]
pub(crate) struct PendingToolActivation(pub Option<ActivateToolRequest>);

#[derive(Component)]
pub(crate) struct ClientToolInstance;

struct ToolCopy {
    entity: Entity,
    settings: Tool,
}

#[derive(Resource, Default)]
pub(crate) struct ClientToolScripts {
    owner: Option<(Entity, u32)>,
    tools: bevy::platform::collections::HashMap<i32, ToolCopy>,
    equipped: Option<Entity>,
    announced: Option<Entity>,
}

pub(crate) fn sync_tool_scripts(world: &mut World) {
    world.resource_scope(|world, mut state: Mut<ClientToolScripts>| {
        let mut players = world.query_filtered::<(
            Entity,
            &PlayerLife,
            &CharacterLink,
            &ToolLoadout,
            Option<&EquippedTool>,
        ), With<LocalPlayer>>();
        let player = players
            .single(world)
            .ok()
            .filter(|(_, life, ..)| life.is_alive());
        let owner = player.map(|(player, life, ..)| (player, life.generation()));
        let player = player.map(|(player, life, character, loadout, equipped)| {
            let slots = loadout.slots().to_vec();
            let equipped = equipped
                .filter(|tool| {
                    tool.generation == life.generation() && Some(tool.id) == loadout.equipped_id()
                })
                .and_then(|tool| Some((tool.id, tool.model.as_ref()?)))
                .filter(|(_, model)| model.scripts.iter().any(|script| script.script_type == 1))
                .map(|(id, model)| {
                    let scripts = (state.owner == owner)
                        .then(|| state.tools.get(&id))
                        .flatten()
                        .filter(|copy| world.get::<Tool>(copy.entity).is_some())
                        .is_none()
                        .then(|| model.scripts.clone());
                    (id, model.name.clone(), model.settings, scripts)
                });
            (player, character.model, slots, equipped)
        });
        if state.owner != owner {
            for (_, copy) in state.tools.drain() {
                world.despawn(copy.entity);
            }
            state.owner = owner;
            state.equipped = None;
            state.announced = None;
        }
        let Some((player, character, slots, equipped)) = player else {
            return;
        };
        let tools = &mut state.tools;
        tools.retain(|id, copy| {
            let exists = world.get::<Tool>(copy.entity).is_some();
            if exists && !slots.contains(&Some(*id)) {
                world.despawn(copy.entity);
                return false;
            }
            exists
        });
        let current = equipped.map(|(id, name, settings, scripts)| {
            let copy = tools.entry(id).or_insert_with(|| {
                let entity = world
                    .spawn((Name::new(name.clone()), settings, ClientToolInstance))
                    .id();
                for script in scripts.into_iter().flatten() {
                    let mut child = world.spawn((Name::new(script.name.clone()), ChildOf(entity)));
                    match script.script_type {
                        1 => child.insert(LocalScript {
                            code: script.code.clone(),
                            enabled: script.enabled,
                            ..default()
                        }),
                        2 => child.insert(ModuleScript {
                            code: script.code.clone(),
                        }),
                        _ => continue,
                    };
                }
                ToolCopy { entity, settings }
            });
            if copy.settings != settings {
                copy.settings = settings;
                world.entity_mut(copy.entity).insert(settings);
            }
            if world
                .get::<Name>(copy.entity)
                .is_some_and(|current| current.as_str() != name)
            {
                world.entity_mut(copy.entity).insert(Name::new(name));
            }
            copy.entity
        });
        let previous = std::mem::replace(&mut state.equipped, current);
        if previous == current {
            return;
        }
        if let Some(previous) = previous.filter(|&entity| world.get_entity(entity).is_ok()) {
            let backpack = world
                .get::<Children>(player)
                .into_iter()
                .flatten()
                .copied()
                .find(|&child| world.get::<Backpack>(child).is_some());
            let mut tool = world.entity_mut(previous);
            if let Some(backpack) = backpack {
                tool.insert(ChildOf(backpack));
            } else {
                tool.remove::<ChildOf>();
            }
            tool.insert(DetachedInstance::default());
        }
        if let Some(current) = current {
            world
                .entity_mut(current)
                .remove::<DetachedInstance>()
                .insert(ChildOf(character));
        }
    });
}

pub(crate) fn dispatch_equip_events(world: &mut World) {
    let (owner, previous, current) = {
        let mut state = world.resource_mut::<ClientToolScripts>();
        let current = state.equipped;
        (
            state.owner,
            std::mem::replace(&mut state.announced, current),
            current,
        )
    };
    if previous == current {
        return;
    }
    if let Some(previous) = previous.filter(|&entity| world.get::<Tool>(entity).is_some()) {
        dispatch_args(world, previous, "Unequipped", |_| {
            Ok(mlua::MultiValue::new())
        });
    }
    if let (Some((player, _)), Some(current)) = (owner, current) {
        dispatch_args(world, current, "Equipped", |lua| {
            Ok(mlua::MultiValue::from_iter([mlua::Value::UserData(
                Mouse::get(lua, player)?,
            )]))
        });
    }
}

pub(crate) fn dispatch_activation(world: &mut World) {
    let Some(request) = world.resource_mut::<PendingToolActivation>().0.take() else {
        return;
    };
    if world
        .get_resource::<crate::scripting::userdata::mouse::CursorRay>()
        .is_none_or(|ray| ray.0.is_none())
    {
        return;
    }
    let mut connections =
        world.query_filtered::<&mut MessageSender<ActivateToolRequest>, With<Connected>>();
    let Some(mut sender) = connections.iter_mut(world).next() else {
        return;
    };
    sender.send::<GameChannel>(request);
    if let Some(tool) = world.resource::<ClientToolScripts>().equipped
        && world.get::<Tool>(tool).is_some_and(|tool| tool.enabled)
    {
        dispatch_args(world, tool, "Activated", |_| Ok(mlua::MultiValue::new()));
    }
}
