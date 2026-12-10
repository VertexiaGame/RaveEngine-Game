use crate::common::game::assets::components::{Texture, TexturePixels};
use avian3d::prelude::*;
use bevy::prelude::*;
use mlua::prelude::*;
use crate::common::game::bricks::components::{
    Brick, BrickColor, BrickPhysics, BrickShapeComponent,
};
use crate::common::net::components::NetworkTransform;
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
use super::core::{Instance, class_name_of, last_boolean_arg, last_string_arg};

pub(crate) fn is_workspace(world: &World, entity: Entity) -> bool {
    world
        .get::<Name>(entity)
        .map_or(false, |n| n.as_str() == "Workspace")
}

pub(crate) fn is_managed(world: &World, entity: Entity) -> bool {
    world.get::<Brick>(entity).is_some()
        || world.get::<ServerScript>(entity).is_some()
        || world.get::<LocalScript>(entity).is_some()
        || world.get::<ModuleScript>(entity).is_some()
        || world
            .get::<crate::common::game::assets::components::Image>(entity)
            .is_some()
        || world
            .get::<crate::common::game::assets::components::Texture>(entity)
            .is_some()
        || world
            .get::<crate::common::game::assets::components::Mesh>(entity)
            .is_some()
        || world
            .get::<crate::common::game::assets::components::Sound>(entity)
            .is_some()
}

pub(crate) fn direct_children(world: &World, entity: Entity) -> Vec<Entity> {
    let mut children = Vec::new();
    if is_workspace(world, entity) {
        if let Some(children_comp) = world.get::<Children>(entity) {
            children.extend(children_comp.to_vec());
        }
        for archetype in world.archetypes().iter() {
            for location in archetype.entities() {
                let child = location.id();
                if child == entity {
                    continue;
                }
                if world.get::<ChildOf>(child).is_some() {
                    continue;
                }
                if is_managed(world, child)
                    && (world.get::<crate::common::game::bricks::components::SpawnLocation>(child).is_none()
                        || world.get::<crate::server::player::spawn::MapSpawnLocation>(child).is_some()
                        || world.get::<lightyear::prelude::Replicated>(child).is_some())
                {
                    children.push(child);
                }
            }
        }
    } else if let Some(children_comp) = world.get::<Children>(entity) {
        children.extend(children_comp.to_vec());
    }
    children
}

pub(crate) fn descendants(world: &World, entity: Entity) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut stack = direct_children(world, entity);
    while let Some(child) = stack.pop() {
        out.push(child);
        if let Some(children_comp) = world.get::<Children>(child) {
            stack.extend(children_comp.to_vec());
        }
    }
    out
}

pub(crate) fn try_get_hierarchy(
    lua: &Lua,
    this: &Instance,
    world: &mut World,
    key: &str,
) -> Option<LuaResult<LuaValue>> {
    match key {
        "Parent" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(child_of) = world.get::<ChildOf>(this.entity) {
                    if world.get::<crate::common::game::bricks::components::SpawnLocation>(this.entity).is_some()
                        && is_workspace(world, child_of.parent())
                    {
                        return lua.create_userdata(crate::scripting::services::workspace::WorkspaceService).map(LuaValue::UserData);
                    }
                    lua.create_userdata(Instance {
                        entity: child_of.parent(),
                    })
                    .map(LuaValue::UserData)
                } else if world.get::<crate::server::player::spawn::MapSpawnLocation>(this.entity).is_some() {
                    use crate::scripting::services::workspace::WorkspaceService;
                    lua.create_userdata(WorkspaceService).map(LuaValue::UserData)
                } else {
                    Ok(LuaValue::Nil)
                }
            })(),
        ),
        "GetChildren" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, _: LuaMultiValue| {
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &*world_ref.0 };
                        let children = direct_children(world, entity);
                        let table = lua.create_table()?;
                        for (i, child) in children.into_iter().enumerate() {
                            table.set(i + 1, Instance { entity: child })?;
                        }
                        Ok(LuaValue::Table(table))
                    },
                )?))
            })(),
        ),
        "GetDescendants" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, _: LuaMultiValue| {
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &*world_ref.0 };
                        let all = descendants(world, entity);
                        let table = lua.create_table()?;
                        for (i, child) in all.into_iter().enumerate() {
                            table.set(i + 1, Instance { entity: child })?;
                        }
                        Ok(LuaValue::Table(table))
                    },
                )?))
            })(),
        ),
        "GetParent" => Some(
            (|| -> LuaResult<LuaValue> {
                let parent_opt = world.get::<ChildOf>(this.entity).map(|co| co.parent());
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, _: LuaMultiValue| {
                        if let Some(parent) = parent_opt {
                            lua.create_userdata(Instance { entity: parent })
                                .map(LuaValue::UserData)
                        } else {
                            Ok(LuaValue::Nil)
                        }
                    },
                )?))
            })(),
        ),
        "IsA" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, args: LuaMultiValue| {
                        let want = last_string_arg(&args).ok_or_else(|| {
                            mlua::Error::RuntimeError("IsA expects a class name".to_string())
                        })?;
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &*world_ref.0 };
                        let class = class_name_of(world, entity);
                        let is = want == "Instance"
                            || class == want
                            || (want == "BasePart" && matches!(class, "Part" | "SpawnLocation"))
                            || (want == "Part" && class == "SpawnLocation");
                        Ok(LuaValue::Boolean(is))
                    },
                )?))
            })(),
        ),
        "FindFirstChild" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, args: LuaMultiValue| {
                        let name_to_find = last_string_arg(&args).ok_or_else(|| {
                            mlua::Error::RuntimeError(
                                "FindFirstChild expects a name".to_string(),
                            )
                        })?;
                        let recursive = last_boolean_arg(&args).unwrap_or(false);
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &*world_ref.0 };
                        let search: Vec<Entity> = if recursive {
                            descendants(world, entity)
                        } else {
                            direct_children(world, entity)
                        };
                        for child in search {
                            if world
                                .get::<Name>(child)
                                .is_some_and(|n| n.as_str() == name_to_find)
                            {
                                return lua
                                    .create_userdata(Instance { entity: child })
                                    .map(LuaValue::UserData);
                            }
                        }
                        Ok(LuaValue::Nil)
                    },
                )?))
            })(),
        ),
        "FindFirstChildOfClass" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, args: LuaMultiValue| {
                        let want = last_string_arg(&args).ok_or_else(|| {
                            mlua::Error::RuntimeError(
                                "FindFirstChildOfClass expects a class name".to_string(),
                            )
                        })?;
                        let recursive = last_boolean_arg(&args).unwrap_or(false);
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &*world_ref.0 };
                        let search: Vec<Entity> = if recursive {
                            descendants(world, entity)
                        } else {
                            direct_children(world, entity)
                        };
                        for child in search {
                            if class_name_of(world, child) == want {
                                return lua
                                    .create_userdata(Instance { entity: child })
                                    .map(LuaValue::UserData);
                            }
                        }
                        Ok(LuaValue::Nil)
                    },
                )?))
            })(),
        ),
        "WaitForChild" => Some(
            (|| -> LuaResult<LuaValue> {
                Ok(LuaValue::Function(
                    lua.globals().get::<LuaFunction>("__vertigo_waitforchild")?,
                ))
            })(),
        ),
        "Clone" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, _: LuaMultiValue| {
                        crate::scripting::vm::sandbox::try_spawn_entity(lua)?;
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &mut *world_ref.0 };
                        if world.get_entity(entity).is_err() {
                            return Err(mlua::Error::RuntimeError(
                                "Instance to clone has been destroyed".to_string(),
                            ));
                        }
                        let (
                            transform,
                            name,
                            shape,
                            phys,
                            color,
                            layers,
                            is_brick,
                            parent,
                            server_code,
                            local_code,
                            module_code,
                            image,
                            mesh,
                            sound,
                        ) = {
                            let transform =
                                world.get::<Transform>(entity).cloned().unwrap_or_default();
                            let name = world
                                .get::<Name>(entity)
                                .cloned()
                                .unwrap_or_else(|| Name::new("Clone"));
                            let shape = world.get::<BrickShapeComponent>(entity).cloned();
                            let phys = world.get::<BrickPhysics>(entity).cloned();
                            let color = world.get::<BrickColor>(entity).cloned();
                            let layers = world.get::<CollisionLayers>(entity).cloned();
                            let is_brick = world.get::<Brick>(entity).is_some();
                            let parent = world
                                .get::<ChildOf>(entity)
                                .map(|co| co.parent())
                                .filter(|parent| world.get_entity(*parent).is_ok());
                            let server_code =
                                world.get::<ServerScript>(entity).map(|s| s.code.clone());
                            let local_code =
                                world.get::<LocalScript>(entity).map(|s| s.code.clone());
                            let module_code =
                                world.get::<ModuleScript>(entity).map(|s| s.code.clone());
                            let image = world
                                .get::<crate::common::game::assets::components::Image>(entity)
                                .cloned();
                            let mesh = world
                                .get::<crate::common::game::assets::components::Mesh>(entity)
                                .cloned();
                            let sound = world
                                .get::<crate::common::game::assets::components::Sound>(entity)
                                .cloned();
                            (
                                transform,
                                name,
                                shape,
                                phys,
                                color,
                                layers,
                                is_brick,
                                parent,
                                server_code,
                                local_code,
                                module_code,
                                image,
                                mesh,
                                sound,
                            )
                        };
                        let spawn_location = world.get::<crate::common::game::bricks::components::SpawnLocation>(entity).copied();
                        let had_mesh = mesh.is_some();
                        let texture = world.get::<Texture>(entity).copied();
                        let pixels = world.get::<TexturePixels>(entity).cloned();
                        let texture_children: Vec<_> = world.get::<Children>(entity)
                            .into_iter()
                            .flat_map(Children::iter)
                            .filter_map(|child| {
                                let texture = *world.get::<Texture>(child)?;
                                let name = world.get::<Name>(child).cloned().unwrap_or_else(|| Name::new("Texture"));
                                Some((name, texture, world.get::<TexturePixels>(child).cloned()))
                            })
                            .collect();
                        let mut new_entity = world.spawn((transform, name));
                        if let Some(spawn_location) = spawn_location {
                            new_entity.insert((spawn_location, RigidBodyDisabled));
                        }
                        if is_brick {
                            new_entity.insert(Brick);
                        }
                        if is_brick || had_mesh {
                            new_entity.insert(NetworkTransform {
                                translation: transform.translation,
                                rotation: transform.rotation,
                                scale: transform.scale,
                                velocity: Vec3::ZERO,
                                teleport_epoch: 0,
                            });
                        }
                        if let Some(s) = shape {
                            new_entity.insert(s);
                        }
                        if let Some(p) = phys.or_else(|| had_mesh.then(BrickPhysics::default)) {
                            new_entity.insert(p);
                        }
                        if let Some(c) = color {
                            new_entity.insert(c);
                        }
                        if let Some(l) = layers {
                            new_entity.insert(l);
                        }
                        if let Some(code) = server_code {
                            new_entity.insert(ServerScript { code, ..default() });
                        }
                        if let Some(code) = local_code {
                            new_entity.insert(LocalScript { code, ..default() });
                        }
                        if let Some(code) = module_code {
                            new_entity.insert(ModuleScript { code });
                        }
                        if let Some(img) = image {
                            new_entity.insert(img);
                        }
                        if let Some(m) = mesh {
                            new_entity.insert(m);
                        }
                        if let Some(s) = sound {
                            new_entity.insert(s);
                        }
                        if let Some(texture) = texture {
                            new_entity.insert(texture);
                        }
                        if let Some(pixels) = pixels {
                            new_entity.insert(pixels);
                        }
                        if spawn_location.is_none() {
                            new_entity.insert(lightyear::prelude::Replicate::default());
                        }
                        let new_id = new_entity.id();
                        drop(new_entity);
                        if let Some(parent) = parent.filter(|_| spawn_location.is_none()) {
                            world.entity_mut(parent).add_child(new_id);
                        }
                        for (name, texture, pixels) in texture_children {
                            let mut child = world.spawn((
                                name,
                                texture,
                                ChildOf(new_id),
                                lightyear::prelude::Replicate::default(),
                            ));
                            if let Some(pixels) = pixels {
                                child.insert(pixels);
                            }
                        }
                        lua.create_userdata(Instance { entity: new_id })
                            .map(LuaValue::UserData)
                    },
                )?))
            })(),
        ),
        "SetPixels" if world.get::<Texture>(this.entity).is_some() => Some(
            lua.create_function(|lua, (instance, width, height, rgba): (LuaAnyUserData, u8, u8, mlua::Buffer)| {
                let entity = instance.borrow::<Instance>()?.entity;
                if !(1..=TexturePixels::MAX_SIZE).contains(&width)
                    || !(1..=TexturePixels::MAX_SIZE).contains(&height)
                    || rgba.len() != usize::from(width) * usize::from(height) * 4
                {
                    return Err(mlua::Error::RuntimeError(
                        "Texture:SetPixels expects dimensions from 1 to 16 and an RGBA buffer with four bytes per pixel".into(),
                    ));
                }
                let world_ref = lua.app_data_ref::<crate::scripting::vm::server_vm::WorldRef>().unwrap();
                let world = unsafe { &mut *world_ref.0 };
                if world.get::<Texture>(entity).is_none() {
                    return Err(mlua::Error::RuntimeError("SetPixels requires a Texture".into()));
                }
                world.entity_mut(entity).insert(TexturePixels { width, height, rgba: rgba.to_vec() });
                Ok(())
            }).map(LuaValue::Function),
        ),
        "Destroy" => Some(
            (|| -> LuaResult<LuaValue> {
                let entity = this.entity;
                Ok(LuaValue::Function(lua.create_function(
                    move |lua, _: LuaMultiValue| {
                        let world_ref = lua
                            .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                            .unwrap();
                        let world = unsafe { &mut *world_ref.0 };
                        if world.get_entity(entity).is_ok() {
                            world.entity_mut(entity).despawn();
                        }
                        Ok(())
                    },
                )?))
            })(),
        ),
        _ => None,
    }
}

pub(crate) fn try_set_hierarchy(
    lua: &Lua,
    this: &Instance,
    world: &mut World,
    key: &str,
    value: LuaValue,
) -> Option<LuaResult<()>> {
    let _ = lua;
    match key {
        "Parent" => Some(
            (|| -> LuaResult<()> {
                use crate::server::player::spawn::MapSpawnLocation;
                match value {
                    LuaValue::UserData(ud) => {
                        if ud.is::<crate::scripting::services::workspace::WorkspaceService>() {
                            if let Some(workspace) = super::find_service_entity(world, "Workspace") {
                                world.entity_mut(this.entity).remove::<MapSpawnLocation>().insert(ChildOf(workspace));
                            }
                        } else if let Ok(parent_inst) = ud.borrow::<Instance>() {
                            if world.get_entity(parent_inst.entity).is_ok() {
                                world.entity_mut(this.entity).remove::<MapSpawnLocation>();
                                world.entity_mut(parent_inst.entity).add_child(this.entity);
                            } else {
                                return Err(mlua::Error::RuntimeError(
                                    "Parent instance has been destroyed".to_string(),
                                ));
                            }
                        }
                    }
                    LuaValue::Nil => {
                        world.entity_mut(this.entity).remove::<(ChildOf, MapSpawnLocation)>();
                    }
                    _ => {}
                }
                Ok(())
            })(),
        ),
        _ => None,
    }
}
