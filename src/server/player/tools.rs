use crate::common::core::vrtx::VrtxTool;
use crate::common::game::bricks::{brick_bounding_half_extents, components::BrickShapeComponent};
use crate::common::game::movement::{PLAYER_HALF_DEPTH, PLAYER_HALF_HEIGHT, PLAYER_HALF_WIDTH};
use crate::common::game::tools::{
    Backpack, EquippedTool, StarterPack, Tool, ToolModel, capture_held_tool, find_handle,
    spawn_tool_model,
};
use crate::common::net::avatar::AvatarAppearance;
use crate::common::net::messages::{ActivateToolRequest, ToggleToolRequest};
use crate::common::net::player_life::PlayerLife;
use crate::common::net::tool_loadout::ToolLoadout;
use crate::scripting::ecs::{DetachedInstance, ServerScript, WorkspaceRoot};
use crate::scripting::plugin::player_life::{CharacterLink, dispatch_args};
use crate::scripting::userdata::instance::{
    cloning::{clone_tree, instance_tree},
    hierarchy::{detach, set_parent},
};
use crate::server::ClientPlayerMap;
use avian3d::prelude::ColliderAabb;
use bevy::prelude::*;
use lightyear::prelude::*;

#[derive(Component, Clone, PartialEq)]
struct PlayerTools {
    generation: u32,
    backpack: Option<Entity>,
    character: Entity,
    gear: i32,
    next_id: i32,
    items: Vec<(Entity, i32)>,
    held: Option<Entity>,
    handle: Option<(Entity, Transform)>,
}

pub(crate) fn load_tools(commands: &mut Commands, starter_pack: Entity, tools: Vec<VrtxTool>) {
    for tool in &tools {
        if tool.starter_pack {
            let (root, _) = spawn_tool_model(
                commands,
                tool,
                ToolModel::Template,
                Some((starter_pack, tool.transform)),
            );
            commands.queue(move |world: &mut World| {
                let mut pending = vec![root];
                while let Some(entity) = pending.pop() {
                    pending.extend(
                        world
                            .get::<Children>(entity)
                            .into_iter()
                            .flat_map(Children::iter),
                    );
                    let replicate = world
                        .get::<crate::common::net::components::NetworkTransform>(entity)
                        .is_some()
                        .then(Replicate::default);
                    detach(world.entity_mut(entity), replicate);
                }
            });
        } else {
            spawn_tool_model(commands, tool, ToolModel::World, None);
        }
    }
}

fn children_with_tools(world: &World, parent: Entity) -> Vec<Entity> {
    world
        .get::<Children>(parent)
        .into_iter()
        .flat_map(Children::iter)
        .filter(|&entity| world.get::<Tool>(entity).is_some())
        .collect()
}

pub(crate) fn prepare_backpacks(world: &mut World) {
    let mut query = world.query::<(
        Entity,
        &PlayerLife,
        &CharacterLink,
        &ToolLoadout,
        Option<&PlayerTools>,
    )>();
    let players: Vec<_> = query
        .iter(world)
        .filter_map(|(player, life, character, loadout, tools)| {
            let gear = tools.map_or_else(
                || {
                    loadout
                        .slots()
                        .iter()
                        .flatten()
                        .copied()
                        .find(|&id| id > 0)
                        .unwrap_or(0)
                },
                |state| state.gear,
            );
            let has_backpack = tools.is_some_and(|tools| tools.backpack.is_some());
            let needs_update = if life.is_alive() {
                tools.is_none_or(|tools| {
                    tools.generation != life.generation()
                        || tools.character != character.model
                        || !has_backpack
                })
            } else {
                has_backpack
            };
            needs_update.then_some((player, *life, character.model, gear))
        })
        .collect();
    if players.is_empty() {
        return;
    }
    let mut packs = world.query_filtered::<Entity, With<StarterPack>>();
    let templates = packs
        .iter(world)
        .next()
        .map_or_else(Vec::new, |pack| children_with_tools(world, pack));
    for (player, life, character, gear) in players {
        let previous = world.entity_mut(player).take::<PlayerTools>();
        if let Some(previous) = previous {
            if let Some(backpack) = previous.backpack {
                world.despawn(backpack);
            }
            if let Some(held) = previous.held
                && world.get::<Tool>(held).is_some()
            {
                world.despawn(held);
            }
        }
        let backpack = life.is_alive().then(|| {
            world
                .spawn((
                    Name::new("Backpack"),
                    Backpack,
                    ChildOf(player),
                    Replicate::default(),
                    DisableReplicateHierarchy,
                ))
                .id()
        });
        let loadout = ToolLoadout::from_avatar_tool(if life.is_alive() { gear } else { 0 });
        if let Some(mut avatar) = world.get_mut::<AvatarAppearance>(player) {
            avatar.tool = loadout.equipped_id().unwrap_or(0);
        }
        world.entity_mut(player).remove::<EquippedTool>().insert((
            loadout,
            PlayerTools {
                generation: life.generation(),
                backpack,
                character,
                gear,
                next_id: -1,
                items: Vec::new(),
                held: None,
                handle: None,
            },
        ));
        if let Some(backpack) = backpack {
            for &template in &templates {
                if let Some(tree) = instance_tree(world, template, usize::MAX) {
                    let clone = clone_tree(world, &tree);
                    let _ = set_parent(world, clone, Some(backpack));
                    enable_tool_scripts(world, clone);
                }
            }
        }
    }
}

fn enable_tool_scripts(world: &mut World, tool: Entity) {
    for script in world
        .get::<Children>(tool)
        .map(|children| children.iter().collect::<Vec<_>>())
        .unwrap_or_default()
    {
        if world.get::<ServerScript>(script).is_some()
            && world.get::<DetachedInstance>(script).is_some()
        {
            world.entity_mut(script).remove::<DetachedInstance>();
            if let Some(mut script) = world.get_mut::<ServerScript>(script) {
                script.set_changed();
            }
        }
    }
}

fn workspace_tool(world: &World, entity: Entity) -> bool {
    if world.get::<DetachedInstance>(entity).is_some() {
        return false;
    }
    let mut current = entity;
    while let Some(parent) = world.get::<ChildOf>(current).map(ChildOf::parent) {
        if world.get::<WorkspaceRoot>(parent).is_some() {
            return true;
        }
        if world.get::<Tool>(parent).is_some()
            || world.get::<StarterPack>(parent).is_some()
            || world.get::<Backpack>(parent).is_some()
        {
            return false;
        }
        current = parent;
    }
    current == entity
}

fn handle_bounds(world: &World, handle: Entity, mut pose: Transform) -> (Vec3, Vec3) {
    if let Some(aabb) = world.get::<ColliderAabb>(handle)
        && aabb.min.is_finite()
        && aabb.max.is_finite()
        && aabb.min.cmple(aabb.max).all()
    {
        return (aabb.min, aabb.max);
    }
    let mut current = handle;
    while let Some(parent) = world.get::<ChildOf>(current).map(ChildOf::parent) {
        if let Some(transform) = world.get::<Transform>(parent) {
            pose = transform.mul_transform(pose);
        }
        current = parent;
    }
    let half = world
        .get::<BrickShapeComponent>(handle)
        .map_or(Vec3::splat(0.14), |shape| {
            brick_bounding_half_extents(shape.shape)
        });
    let linear = pose.compute_affine().matrix3;
    let radius = Vec3::from(linear.x_axis.abs()) * half.x
        + Vec3::from(linear.y_axis.abs()) * half.y
        + Vec3::from(linear.z_axis.abs()) * half.z;
    (pose.translation - radius, pose.translation + radius)
}

pub(crate) fn collect_world_tools(world: &mut World) {
    let mut query = world.query::<(Entity, &Tool)>();
    let tools: Vec<_> = query
        .iter(world)
        .filter_map(|(tool, settings)| {
            if settings.disable_step_pickup || !workspace_tool(world, tool) {
                return None;
            }
            let (handle, pose) = find_handle(world, tool)?;
            let (min, max) = handle_bounds(world, handle, pose);
            Some((tool, min, max))
        })
        .collect();
    if tools.is_empty() {
        return;
    }
    let mut players = world.query::<(&Transform, &PlayerLife, &PlayerTools)>();
    let players: Vec<_> = players
        .iter(world)
        .filter_map(|(pose, life, inventory)| {
            life.is_alive()
                .then_some(inventory.backpack)
                .flatten()
                .map(|pack| (pose.translation, pack))
        })
        .collect();
    let half = Vec3::new(
        PLAYER_HALF_WIDTH,
        PLAYER_HALF_HEIGHT + 0.06,
        PLAYER_HALF_DEPTH,
    );
    for (tool, min, max) in tools {
        if let Some(&(_, pack)) = players
            .iter()
            .filter(|(position, _)| {
                (*position + half).cmpge(min).all() && (*position - half).cmple(max).all()
            })
            .min_by(|(a, a_pack), (b, b_pack)| {
                let center = (min + max) * 0.5;
                a.distance_squared(center)
                    .total_cmp(&b.distance_squared(center))
                    .then(a_pack.cmp(b_pack))
            })
        {
            let _ = set_parent(world, tool, Some(pack));
        }
    }
}

pub(crate) fn sync_tool_inventories(world: &mut World) {
    let mut query = world.query::<(Entity, &PlayerLife, &PlayerTools)>();
    let players: Vec<_> = query
        .iter(world)
        .filter_map(|(entity, life, tools)| {
            (life.is_alive() && tools.generation == life.generation())
                .then_some(tools.backpack)
                .flatten()
                .map(|pack| (entity, pack, tools.character))
        })
        .collect();
    for (player, backpack, character) in players {
        let mut inventory = world
            .get::<PlayerTools>(player)
            .cloned()
            .expect("player inventory");
        let mut owned = children_with_tools(world, backpack);
        let mut held = None;
        let mut handle = None;
        for tool in children_with_tools(world, character) {
            if held.is_none() && let Some(part) = find_handle(world, tool) {
                held = Some(tool);
                handle = Some(part);
            } else {
                let _ = set_parent(world, tool, Some(backpack));
            }
            owned.push(tool);
        }
        let mut loadout = world
            .get::<ToolLoadout>(player)
            .cloned()
            .unwrap_or_default();
        inventory.items.retain(|(tool, id)| {
            if owned.contains(tool) {
                true
            } else {
                loadout.remove_tool(*id);
                false
            }
        });
        for tool in owned {
            if inventory.items.iter().any(|&(entity, _)| entity == tool) {
                continue;
            }
            let id = inventory.next_id;
            let Some(next) = id.checked_sub(1) else {
                continue;
            };
            inventory.next_id = next;
            inventory.items.push((tool, id));
            loadout.add_tool(
                id,
                world
                    .get::<Name>(tool)
                    .map_or_else(|| "Tool".into(), ToString::to_string),
            );
            enable_tool_scripts(world, tool);
        }
        for &(tool, id) in &inventory.items {
            if let Some(slot) = loadout.slots().iter().position(|&item| item == Some(id))
                && let Some(name) = world.get::<Name>(tool)
                && loadout.name(slot) != Some(name.as_str())
            {
                loadout.rename_tool(slot, name.as_str());
            }
        }
        let previous = std::mem::replace(&mut inventory.held, held);
        let previous_handle = std::mem::replace(&mut inventory.handle, handle);
        let held_id = held.and_then(|held| {
            inventory
                .items
                .iter()
                .find(|item| item.0 == held)
                .map(|item| item.1)
        });
        if let Some(id) = held_id {
            loadout.equip(Some(id));
        } else if loadout.equipped_id().is_some_and(|id| id < 0) {
            loadout.equip(None);
        }
        let equipped_id = loadout.equipped_id().unwrap_or(0);
        let should_refresh = held_id.is_some()
            && (held != previous
                || handle != previous_handle
                || world.get::<EquippedTool>(player).is_none_or(|current| {
                    held.and_then(|tool| world.get::<Tool>(tool))
                        .is_some_and(|settings| {
                            current
                                .model
                                .as_ref()
                                .is_none_or(|model| model.settings != *settings)
                        })
                }));
        if should_refresh {
            let model = held.and_then(|tool| capture_held_tool(world, tool));
            world.entity_mut(player).insert(EquippedTool {
                id: equipped_id,
                generation: inventory.generation,
                model,
            });
        } else if held_id.is_none() {
            world.entity_mut(player).remove::<EquippedTool>();
        }
        if let Some(mut avatar) = world.get_mut::<AvatarAppearance>(player)
            && avatar.tool != equipped_id
        {
            avatar.tool = equipped_id;
        }
        if world.get::<ToolLoadout>(player) != Some(&loadout) {
            world.entity_mut(player).insert(loadout);
        }
        if world.get::<PlayerTools>(player) != Some(&inventory) {
            world.entity_mut(player).insert(inventory);
        }
        if previous != held {
            if let Some(tool) = previous.filter(|&tool| world.get::<Tool>(tool).is_some()) {
                dispatch_args(world, tool, "Unequipped", |_| Ok(mlua::MultiValue::new()));
            }
            if let Some(tool) = held {
                dispatch_args(world, tool, "Equipped", |_| Ok(mlua::MultiValue::new()));
            }
        }
    }
}

pub(crate) fn handle_tool_toggles(world: &mut World) {
    let mut receivers = world
        .query_filtered::<(&RemoteId, &mut MessageReceiver<ToggleToolRequest>), With<Connected>>();
    let requests: Vec<_> = receivers
        .iter_mut(world)
        .flat_map(|(remote, mut receiver)| {
            let key = remote.0.to_bits();
            receiver
                .receive()
                .map(|request| (key, request))
                .collect::<Vec<_>>()
        })
        .collect();
    for (key, request) in requests {
        let Some(&player) = world.resource::<ClientPlayerMap>().0.get(&key) else {
            continue;
        };
        if !world
            .get::<PlayerLife>(player)
            .is_some_and(|life| life.accepts_input(request.generation))
        {
            continue;
        }
        let Some(loadout) = world.get::<ToolLoadout>(player) else {
            continue;
        };
        let Some(id) = loadout
            .slots()
            .get(request.slot as usize)
            .copied()
            .flatten()
        else {
            continue;
        };
        let equipped = loadout.equipped_id();
        let inventory = world.get::<PlayerTools>(player);
        let requested = (id < 0)
            .then(|| {
                inventory?
                    .items
                    .iter()
                    .find(|item| item.1 == id)
                    .map(|item| item.0)
            })
            .flatten();
        if id < 0 && !requested.is_some_and(|tool| find_handle(world, tool).is_some()) {
            continue;
        }
        if let Some(inventory) = inventory {
            let (backpack, character) = (inventory.backpack, inventory.character);
            for held in children_with_tools(world, character) {
                let _ = set_parent(world, held, backpack);
                enable_tool_scripts(world, held);
            }
            if let Some(requested) = requested.filter(|_| equipped != Some(id)) {
                let _ = set_parent(world, requested, Some(character));
                enable_tool_scripts(world, requested);
            }
        }
        let result = world
            .get_mut::<ToolLoadout>(player)
            .and_then(|mut loadout| loadout.toggle_slot(request.slot));
        if let Some(gear) = result.filter(|gear| *gear >= 0)
            && let Some(mut avatar) = world.get_mut::<AvatarAppearance>(player)
        {
            avatar.tool = gear;
        }
    }
}

pub(crate) fn handle_tool_activation(world: &mut World) {
    let mut receivers = world
        .query_filtered::<(&RemoteId, &mut MessageReceiver<ActivateToolRequest>), With<Connected>>(
        );
    let requests: Vec<_> = receivers
        .iter_mut(world)
        .filter_map(|(remote, mut receiver)| {
            receiver
                .receive()
                .last()
                .map(|request| (remote.0.to_bits(), request))
        })
        .collect();
    for (remote, request) in requests {
        let Some(&player) = world.resource::<ClientPlayerMap>().0.get(&remote) else {
            continue;
        };
        if !world
            .get::<PlayerLife>(player)
            .is_some_and(|life| life.accepts_input(request.generation))
            || world
                .get::<ToolLoadout>(player)
                .and_then(ToolLoadout::equipped_id)
                != Some(request.tool)
        {
            continue;
        }
        if let Some(tool) = world
            .get::<PlayerTools>(player)
            .and_then(|inventory| inventory.held)
            && world.get::<Tool>(tool).is_some_and(|tool| tool.enabled)
            && find_handle(world, tool).is_some()
        {
            dispatch_args(world, tool, "Activated", |_| Ok(mlua::MultiValue::new()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::game::tools::new_tool;
    use crate::common::net::components::Player;

    #[test]
    fn live_starter_pack_clones_into_each_backpack_and_refreshes_on_respawn() {
        let mut app = App::new();
        app.add_systems(
            Update,
            (
                crate::scripting::plugin::player_life::prepare_characters,
                prepare_backpacks,
                collect_world_tools,
                sync_tool_inventories,
            )
                .chain(),
        );
        let world = app.world_mut();
        let pack = StarterPack::spawn(&mut world.commands()).id();
        let mut placed = new_tool(Transform::IDENTITY, false);
        placed.name = "Pickup".into();
        let mut disabled = placed.clone();
        disabled.name = "Disabled".into();
        disabled.settings.disable_step_pickup = true;
        load_tools(
            &mut world.commands(),
            pack,
            vec![new_tool(Transform::IDENTITY, true), placed, disabled],
        );
        world.flush();
        let template = children_with_tools(world, pack)[0];
        world
            .entity_mut(template)
            .insert(Name::new("Live template"));
        let mut players = Vec::new();
        for _ in 0..2 {
            players.push(
                world
                    .spawn((
                        Player::default(),
                        PlayerLife::default(),
                        AvatarAppearance::default(),
                        Transform::IDENTITY,
                        ToolLoadout::default(),
                    ))
                    .id(),
            );
        }
        app.update();
        let world = app.world_mut();
        let owners: Vec<_> = players
            .iter()
            .map(|&player| world.get::<PlayerTools>(player).unwrap())
            .collect();
        assert_eq!(
            owners.iter().map(|owner| owner.items.len()).sum::<usize>(),
            3
        );
        assert_ne!(owners[0].items[0].0, owners[1].items[0].0);
        for owner in &owners {
            let item = owner.items[0].0;
            assert_eq!(
                world.get::<ChildOf>(item).unwrap().parent(),
                owner.backpack.unwrap()
            );
            assert_eq!(world.get::<Name>(item).unwrap().as_str(), "Live template");
        }
        let old_backpack = owners[0].backpack.unwrap();
        assert!(
            world
                .query::<(&Name, &Tool)>()
                .iter(world)
                .any(|(name, _)| name.as_str() == "Disabled")
        );
        world.entity_mut(template).insert(Name::new("Next spawn"));
        world
            .get_mut::<PlayerLife>(players[0])
            .unwrap()
            .respawn(Vec3::ZERO);
        app.update();
        let world = app.world();
        assert!(world.get_entity(old_backpack).is_err());
        let player = world.get::<PlayerTools>(players[0]).unwrap();
        assert_eq!(player.items.len(), 1);
        assert_eq!(
            world.get::<Name>(player.items[0].0).unwrap().as_str(),
            "Next spawn"
        );
    }
}
