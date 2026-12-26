use crate::common::game::detectors::{ClickDetector, Folder, Model};
use crate::common::net::components::NetworkTransform;
use crate::scripting::userdata::instance::hierarchy::{detach, resolve_parent, set_parent};
use crate::scripting::vm::client_vm::ClientScriptContext;
use crate::scripting::vm::sandbox::try_spawn_entity;
use bevy::prelude::*;
use lightyear::prelude::Replicate;
use mlua::prelude::*;
pub fn register_instance(lua: &Lua) -> mlua::Result<()> {
    let instance_class = lua.create_table()?;
    instance_class.set(
        "new",
        lua.create_function(|lua, (class_name, parent): (String, LuaValue)| {
            use crate::common::game::bricks::components::{
                Brick, BrickColor, BrickMaterial, BrickPhysics, BrickShapeComponent,
            };
            use crate::scripting::userdata::instance::Instance;
            let world_ref = lua
                .app_data_ref::<crate::scripting::vm::server_vm::WorldRef>()
                .ok_or_else(|| LuaError::runtime("Instance world is unavailable"))?;
            let world = unsafe { &mut *world_ref.0 };
            let parent = resolve_parent(world, &parent)?;
            let is_spawn = class_name == "SpawnLocation";
            let client_local = lua.app_data_ref::<ClientScriptContext>().is_some();
            let has_network_transform = !client_local
                && matches!(
                    class_name.as_str(),
                    "Part" | "SpawnLocation" | "Mesh" | "Model" | "Tool"
                );
            let replicate = matches!(
                class_name.as_str(),
                "Part" | "Image" | "Mesh" | "Texture" | "Sound" | "Tool"
                    | "ClickDetector" | "DragDetector" | "Model" | "Folder" | "RemoteEvent"
            );
            if !replicate
                && !matches!(
                    class_name.as_str(),
                    "SpawnLocation" | "ForceField"
                )
            {
                return Err(LuaError::runtime(format!(
                    "Instance.new: unsupported class '{class_name}'"
                )));
            }
            try_spawn_entity(lua)?;
            let id = match class_name.as_str() {
                "Part" | "SpawnLocation" => {
                    let mut cmd = world.spawn((
                        Name::new(class_name),
                        Transform::default(),
                        Brick,
                        BrickShapeComponent::default(),
                        BrickPhysics::default(),
                        BrickColor::default(),
                        BrickMaterial::default(),
                        avian3d::prelude::RigidBody::Static,
                        avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
                    ));
                    if is_spawn {
                        use crate::common::game::bricks::components::SpawnLocation;
                        cmd.insert((
                            SpawnLocation::default(),
                            avian3d::prelude::RigidBodyDisabled,
                            Transform::IDENTITY.with_scale(SpawnLocation::SIZE_SCALE),
                            BrickColor {
                                color: Color::srgb(0.82, 0.84, 0.88),
                            },
                        ));
                    }
                    cmd.id()
                }
                "Tool" => world.spawn((
                    Name::new(class_name), crate::common::game::tools::Tool::default(),
                    lightyear::prelude::DisableReplicateHierarchy,
                )).id(),
                "RemoteEvent" => world.spawn((Name::new(class_name), crate::scripting::ecs::RemoteEvent)).id(),
                "Folder" => world
                    .spawn((Name::new(class_name), Folder))
                    .id(),
                "Model" => world.spawn((Name::new(class_name), Model)).id(),
                "ClickDetector" | "DragDetector" => {
                    let detector = ClickDetector::new(class_name == "DragDetector");
                    world.spawn((Name::new(detector.class_name()), detector)).id()
                }
                "ForceField" => world
                    .spawn((
                        Name::new(class_name),
                        crate::scripting::plugin::player_life::ForceField,
                    ))
                    .id(),
                "Image" => world
                    .spawn((
                        Name::new(class_name),
                        Transform::default(),
                        crate::common::game::assets::components::Image::default(),
                    ))
                    .id(),
                "Mesh" => world
                    .spawn((
                        Name::new(class_name),
                        Transform::default(),
                        crate::common::game::assets::components::Mesh::default(),
                    ))
                    .id(),
                "Texture" => world
                    .spawn((
                        Name::new(class_name),
                        Transform::default(),
                        crate::common::game::assets::components::Texture::default(),
                    ))
                    .id(),
                "Sound" => world
                    .spawn((
                        Name::new(class_name),
                        Transform::default(),
                        crate::common::game::assets::components::Sound::default(),
                    ))
                    .id(),
                _ => unreachable!(),
            };
            let handle = match lua.create_userdata(Instance { entity: id }) {
                Ok(handle) => handle,
                Err(error) => {
                    world.despawn(id);
                    return Err(error);
                }
            };
            let mut entity = world.entity_mut(id);
            if has_network_transform {
                let transform = *entity
                    .get::<Transform>()
                    .expect("spatial instance has a Transform");
                entity.insert(NetworkTransform {
                    translation: transform.translation,
                    rotation: transform.rotation,
                    scale: transform.scale,
                    ..default()
                });
            }
            detach(entity, (replicate && !client_local).then(Replicate::default));
            if parent.is_some() {
                set_parent(world, id, parent)?;
            }
            Ok(LuaValue::UserData(handle))
        })?,
    )?;
    lua.globals().set("Instance", instance_class)?;
    let task: LuaTable = lua.globals().get("task")?;
    let wait_for_child_impl: LuaFunction = lua
        .load(
            "return function(wait)
            return function(self, name, timeout)
                assert(type(name) == 'string', 'WaitForChild expects a name')
                assert(timeout == nil or (type(timeout) == 'number' and timeout == timeout),
                    'WaitForChild expects a numeric timeout')
                local remaining = timeout
                while true do
                    local child = self:FindFirstChild(name)
                    if child then return child end
                    if remaining ~= nil and remaining <= 0 then return nil end
                    local elapsed = wait()
                    if remaining ~= nil then remaining = remaining - elapsed end
                end
            end
        end",
        )
        .eval::<LuaFunction>()?
        .call(task.get::<LuaFunction>("wait")?)?;
    lua.set_named_registry_value("Instance.WaitForChild", wait_for_child_impl)?;
    Ok(())
}
