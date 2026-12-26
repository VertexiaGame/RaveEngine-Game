use super::cloning::clone_instance;
use crate::common::game::tools::{Backpack, StarterPack, Tool};
use super::core::{Instance, class_name_of, is_service, last_boolean_arg, last_string_arg};
use crate::common::game::assets::components::{Image, Mesh, Sound, Texture, TexturePixels};
use crate::common::game::bricks::components::{Brick, SpawnLocation};
use crate::scripting::ecs::{
    DetachedInstance, LocalScript, ModuleScript, ServerScript, WorkspaceRoot,
};
use crate::scripting::services::{starter_pack::StarterPackService, workspace::WorkspaceService};
use crate::scripting::vm::server_vm::WorldRef;
use crate::server::player::spawn::MapSpawnLocation;
use avian3d::prelude::{ColliderDisabled, RigidBodyDisabled};
use bevy::ecs::world::EntityWorldMut;
use bevy::prelude::*;
use lightyear::prelude::{Replicate, Replicated};
use mlua::prelude::*;

pub(crate) fn is_workspace(world: &World, entity: Entity) -> bool {
    world.get::<WorkspaceRoot>(entity).is_some()
}

fn is_managed(world: &World, entity: Entity) -> bool {
    world.get::<Brick>(entity).is_some()
        || world.get::<Tool>(entity).is_some()
        || world.get::<ServerScript>(entity).is_some()
        || world.get::<LocalScript>(entity).is_some()
        || world.get::<ModuleScript>(entity).is_some()
        || world.get::<crate::scripting::ecs::RemoteEvent>(entity).is_some()
        || world.get::<Image>(entity).is_some()
        || world.get::<Texture>(entity).is_some()
        || world.get::<Mesh>(entity).is_some()
        || world.get::<Sound>(entity).is_some()
        || world.get::<crate::common::game::detectors::Model>(entity).is_some()
        || world.get::<crate::common::game::detectors::Folder>(entity).is_some()
}

fn is_implicit_workspace_child(world: &World, entity: Entity) -> bool {
    world.get::<ChildOf>(entity).is_none()
        && world.get::<DetachedInstance>(entity).is_none()
        && !is_workspace(world, entity)
        && is_managed(world, entity)
        && (world.get::<SpawnLocation>(entity).is_none()
            || world.get::<MapSpawnLocation>(entity).is_some()
            || world.get::<Replicated>(entity).is_some())
}

pub(crate) fn parent_of(world: &World, entity: Entity) -> Option<Entity> {
    world
        .get::<ChildOf>(entity)
        .map(ChildOf::parent)
        .or_else(|| {
            is_implicit_workspace_child(world, entity)
                .then(|| super::find_service_entity(world, "Workspace"))
                .flatten()
        })
}

pub(super) fn direct_children(world: &World, entity: Entity) -> impl Iterator<Item = Entity> {
    let children = world
        .get::<Children>(entity)
        .into_iter()
        .flat_map(Children::iter);
    let map_roots = is_workspace(world, entity)
        .then(|| {
            world
                .archetypes()
                .iter()
                .flat_map(|archetype| archetype.entities())
                .map(|location| location.id())
                .filter(|&entity| is_implicit_workspace_child(world, entity))
        })
        .into_iter()
        .flatten();
    children.chain(map_roots)
}

fn descendants(world: &World, entity: Entity) -> impl Iterator<Item = Entity> {
    let mut stack: Vec<_> = direct_children(world, entity).collect();
    stack.reverse();
    std::iter::from_fn(move || {
        let entity = stack.pop()?;
        if let Some(children) = world.get::<Children>(entity) {
            stack.extend(children.iter().rev());
        }
        Some(entity)
    })
}

fn parent_value(lua: &Lua, world: &World, entity: Entity) -> LuaResult<LuaValue> {
    match parent_of(world, entity) {
        Some(parent) if is_workspace(world, parent) => lua.create_userdata(WorkspaceService),
        Some(parent) if world.get::<StarterPack>(parent).is_some() => lua.create_userdata(StarterPackService),
        Some(entity) => lua.create_userdata(Instance { entity }),
        None => return Ok(LuaValue::Nil),
    }
    .map(LuaValue::UserData)
}

crate::scripting::binding_names!(FIELDS { pub(super) PARENT = "Parent" });
crate::scripting::binding_names!(METHODS {
    CLONE = "Clone",
    pub(super) DESTROY = "Destroy",
    FIND_FIRST_CHILD = "FindFirstChild",
    FIND_FIRST_CHILD_OF_CLASS = "FindFirstChildOfClass",
    GET_CHILDREN = "GetChildren",
    GET_DESCENDANTS = "GetDescendants",
    GET_PARENT = "GetParent",
    IS_A = "IsA",
    WAIT_FOR_CHILD = "WaitForChild",
});

enum HierarchyMethod {
    Children { recursive: bool },
    Parent,
    IsA,
    Find { by_class: bool },
    Clone,
}

pub(crate) fn try_get_hierarchy(
    lua: &Lua,
    this: &Instance,
    world: &World,
    key: &str,
) -> Option<LuaResult<LuaValue>> {
    let entity = this.entity;
    let operation = match key {
        PARENT => return Some(parent_value(lua, world, entity)),
        WAIT_FOR_CHILD => return Some(lua.named_registry_value("Instance.WaitForChild")),
        DESTROY => {
            return Some(
                lua.create_function(move |lua, _: LuaMultiValue| {
                    let world_ref = lua
                        .app_data_ref::<WorldRef>()
                        .ok_or_else(|| LuaError::runtime("Instance world is unavailable"))?;
                    let world = unsafe { &mut *world_ref.0 };
                    if is_service(world, entity) || world.get::<Backpack>(entity).is_some() {
                        return Err(LuaError::runtime("Cannot destroy a service"));
                    }
                    if world.get_entity(entity).is_ok() {
                        let descendants: Vec<_> = descendants(world, entity).collect();
                        for child in descendants.into_iter().rev() {
                            world.despawn(child);
                        }
                        world.despawn(entity);
                    }
                    Ok(())
                })
                .map(LuaValue::Function),
            );
        }
        "SetPixels" if world.get::<Texture>(entity).is_some() => {
            return Some(lua.create_function(set_pixels).map(LuaValue::Function));
        }
        GET_CHILDREN => HierarchyMethod::Children { recursive: false },
        GET_DESCENDANTS => HierarchyMethod::Children { recursive: true },
        GET_PARENT => HierarchyMethod::Parent,
        IS_A => HierarchyMethod::IsA,
        FIND_FIRST_CHILD => HierarchyMethod::Find { by_class: false },
        FIND_FIRST_CHILD_OF_CLASS => HierarchyMethod::Find { by_class: true },
        CLONE => HierarchyMethod::Clone,
        _ => return None,
    };
    Some(
        lua.create_function(move |lua, args: LuaMultiValue| {
            let world_ref = lua
                .app_data_ref::<WorldRef>()
                .ok_or_else(|| LuaError::runtime("Instance world is unavailable"))?;
            let world = unsafe { &mut *world_ref.0 };
            if world.get_entity(entity).is_err() {
                return Err(LuaError::runtime("Instance has been destroyed"));
            }
            match operation {
                HierarchyMethod::Children { recursive } => {
                    let handle = |entity| Instance { entity };
                    if recursive {
                        lua.create_sequence_from(descendants(world, entity).map(handle))
                    } else {
                        lua.create_sequence_from(direct_children(world, entity).map(handle))
                    }
                    .map(LuaValue::Table)
                }
                HierarchyMethod::Parent => parent_value(lua, world, entity),
                HierarchyMethod::IsA => {
                    let want = last_string_arg(&args)
                        .ok_or_else(|| LuaError::runtime("IsA expects a class name"))?;
                    let class = class_name_of(world, entity);
                    Ok(LuaValue::Boolean(
                        want == "Instance"
                            || class == want
                            || (want == "BasePart" && matches!(class, "Part" | "SpawnLocation"))
                            || (want == "ClickDetector" && class == "DragDetector")
                            || (want == "Part" && class == "SpawnLocation"),
                    ))
                }
                HierarchyMethod::Find { by_class } => {
                    let want = last_string_arg(&args).ok_or_else(|| {
                        LuaError::runtime(if by_class {
                            "FindFirstChildOfClass expects a class name"
                        } else {
                            "FindFirstChild expects a name"
                        })
                    })?;
                    let recursive = last_boolean_arg(&args).unwrap_or(false);
                    let matches = |&child: &Entity| {
                        if by_class {
                            class_name_of(world, child) == want
                        } else {
                            world
                                .get::<Name>(child)
                                .is_some_and(|name| name.as_str() == want)
                        }
                    };
                    let found = if recursive {
                        descendants(world, entity).find(matches)
                    } else {
                        direct_children(world, entity).find(matches)
                    };
                    match found {
                        Some(entity) => lua
                            .create_userdata(Instance { entity })
                            .map(LuaValue::UserData),
                        None => Ok(LuaValue::Nil),
                    }
                }
                HierarchyMethod::Clone => clone_instance(lua, world, entity),
            }
        })
        .map(LuaValue::Function),
    )
}

fn set_pixels(
    lua: &Lua,
    (instance, width, height, rgba): (LuaAnyUserData, u8, u8, mlua::Buffer),
) -> LuaResult<()> {
    let entity = instance.borrow::<Instance>()?.entity;
    if !(1..=TexturePixels::MAX_SIZE).contains(&width)
        || !(1..=TexturePixels::MAX_SIZE).contains(&height)
        || rgba.len() != usize::from(width) * usize::from(height) * 4
    {
        return Err(LuaError::runtime(
            "Texture:SetPixels expects dimensions from 1 to 16 and an RGBA buffer with four bytes per pixel",
        ));
    }
    let world_ref = lua
        .app_data_ref::<WorldRef>()
        .ok_or_else(|| LuaError::runtime("Instance world is unavailable"))?;
    let world = unsafe { &mut *world_ref.0 };
    if world.get::<Texture>(entity).is_none() {
        return Err(LuaError::runtime("SetPixels requires a Texture"));
    }
    world.entity_mut(entity).insert(TexturePixels {
        width,
        height,
        rgba: rgba.to_vec(),
    });
    Ok(())
}

pub(crate) fn resolve_parent(world: &World, value: &LuaValue) -> LuaResult<Option<Entity>> {
    let entity = match value {
        LuaValue::Nil => return Ok(None),
        LuaValue::UserData(value) if value.is::<WorkspaceService>() => {
            super::find_service_entity(world, "Workspace")
                .ok_or_else(|| LuaError::runtime("Workspace is unavailable"))?
        }
        LuaValue::UserData(value) if value.is::<StarterPackService>() => {
            super::find_service_entity(world, "StarterPack")
                .ok_or_else(|| LuaError::runtime("StarterPack is unavailable"))?
        }
        LuaValue::UserData(value) if value.is::<Instance>() => value.borrow::<Instance>()?.entity,
        _ => return Err(LuaError::runtime("Parent expects an Instance or nil")),
    };
    if world.get_entity(entity).is_err() {
        return Err(LuaError::runtime("Parent instance has been destroyed"));
    }
    Ok(Some(entity))
}

pub(crate) fn set_parent(
    world: &mut World,
    entity: Entity,
    parent: Option<Entity>,
) -> LuaResult<()> {
    if is_service(world, entity) || world.get::<Backpack>(entity).is_some() {
        return Err(LuaError::runtime("Cannot reparent a service"));
    }
    let mut ancestor = parent;
    while let Some(current) = ancestor {
        if current == entity {
            return Err(LuaError::runtime("Parent assignment would create a cycle"));
        }
        ancestor = world.get::<ChildOf>(current).map(ChildOf::parent);
    }

    let mut current = Some(entity);
    let mut tool_tree = false;
    while let Some(ancestor) = current {
        if world.get::<Tool>(ancestor).is_some() {
            tool_tree = true;
            break;
        }
        current = world.get::<ChildOf>(ancestor).map(ChildOf::parent);
    }

    let detached = parent.is_none_or(|parent| {
        world.get::<DetachedInstance>(parent).is_some()
            || (world.get::<Tool>(entity).is_some() && (world.get::<StarterPack>(parent).is_some()
                || world.get::<Backpack>(parent).is_some()
                || world.get::<crate::scripting::plugin::player_life::CharacterModel>(parent).is_some()))
    });
    let was_detached = world.get::<DetachedInstance>(entity).is_some();
    let mut instance = world.entity_mut(entity);
    instance.remove::<MapSpawnLocation>();
    if let Some(parent) = parent {
        instance.insert(ChildOf(parent));
    } else {
        instance.remove::<ChildOf>();
    }
    if !detached && !was_detached {
        return Ok(());
    }

    let mut pending = vec![entity];
    while let Some(entity) = pending.pop() {
        if let Some(children) = world.get::<Children>(entity) {
            pending.extend(children.iter());
        }
        if detached {
            detach_instance(world.entity_mut(entity), None, tool_tree);
        } else if let Some(state) = world.entity_mut(entity).take::<DetachedInstance>() {
            let mut instance = world.entity_mut(entity);
            if let Some(replicate) = state.replication {
                instance.insert(replicate);
            }
            if state.restore_body {
                instance.remove::<RigidBodyDisabled>();
            }
            if state.restore_collider {
                instance.remove::<ColliderDisabled>();
            }
            instance.insert(state.visibility.unwrap_or_default());
            if let Some(mut script) = instance.get_mut::<ServerScript>() {
                script.set_changed();
            }
            if let Some(mut script) = instance.get_mut::<LocalScript>() {
                script.set_changed();
            }
        }
    }
    Ok(())
}

pub(crate) fn detach(instance: EntityWorldMut, replication: Option<Replicate>) {
    detach_instance(instance, replication, false);
}

fn detach_instance(mut instance: EntityWorldMut, replication: Option<Replicate>, tool_tree: bool) {
    if instance.contains::<DetachedInstance>() {
        return;
    }
    let visibility = instance.get::<Visibility>().copied();
    let has_physics = instance.contains::<Brick>() || instance.contains::<Mesh>();
    let spawn_location = instance.contains::<SpawnLocation>();
    let restore_body = has_physics && !spawn_location && !instance.contains::<RigidBodyDisabled>();
    let restore_collider = has_physics && !instance.contains::<ColliderDisabled>();
    let replication = if tool_tree && let Some(previous) = instance.get::<Replicate>().cloned() {
        instance.insert(Replicate::manual(Vec::new()));
        Some(previous)
    } else {
        instance.take::<Replicate>().or(replication)
    };
    instance.remove::<lightyear::prelude::ReplicateLike>();
    instance.insert((
        Visibility::Hidden,
        DetachedInstance {
            replication,
            visibility,
            restore_body,
            restore_collider,
        },
    ));
    if has_physics {
        if tool_tree {
            crate::common::game::physics::bricks::clear_tool_part_physics(&mut instance);
        }
        instance.insert((RigidBodyDisabled, ColliderDisabled));
    }
}
