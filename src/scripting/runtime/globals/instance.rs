use crate::scripting::vm::sandbox::try_spawn_entity;
use bevy::prelude::*;
use mlua::prelude::*;
pub fn register_instance(lua: &Lua) -> mlua::Result<()> {
    let instance_class = lua.create_table()?;
    instance_class.set("new", lua.create_function(|lua, class_name: String| {
        use crate::common::game::bricks::components::{Brick, BrickColor, BrickMaterial, BrickPhysics, BrickShapeComponent};
        use crate::scripting::userdata::instance::Instance;
        try_spawn_entity(lua)?;
        let world_ref = lua.app_data_ref::<crate::scripting::vm::server_vm::WorldRef>().unwrap();
        let world = unsafe { &mut *world_ref.0 };
        let is_spawn = class_name == "SpawnLocation";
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
                        crate::common::net::components::NetworkTransform {
                            scale: SpawnLocation::SIZE_SCALE,
                            ..Default::default()
                        },
                        BrickColor { color: Color::srgb(0.82, 0.84, 0.88) },
                    ));
                } else {
                    cmd.insert(lightyear::prelude::Replicate::default());
                }
                cmd.id()
            }
            "Folder" => {
                world.spawn((Name::new(class_name),)).id()
            }
            "ForceField" => world
                .spawn((Name::new(class_name), crate::scripting::plugin::player_life::ForceField))
                .id(),
            "Image" => {
                world
                    .spawn((
                        Name::new(class_name),
                        Transform::default(),
                        crate::common::game::assets::components::Image::default(),
                        lightyear::prelude::Replicate::default(),
                    ))
                    .id()
            }
            "Mesh" => {
                world
                    .spawn((
                        Name::new(class_name),
                        Transform::default(),
                        crate::common::game::assets::components::Mesh::default(),
                        lightyear::prelude::Replicate::default(),
                    ))
                    .id()
            }
            "Texture" => {
                world
                    .spawn((
                        Name::new(class_name),
                        Transform::default(),
                        crate::common::game::assets::components::Texture::default(),
                        lightyear::prelude::Replicate::default(),
                    ))
                    .id()
            }
            "Sound" => {
                world
                    .spawn((
                        Name::new(class_name),
                        Transform::default(),
                        crate::common::game::assets::components::Sound::default(),
                        lightyear::prelude::Replicate::default(),
                    ))
                    .id()
            }
            _ => {
                return Err(mlua::Error::RuntimeError(format!(
                    "Instance.new: unsupported class '{}' (supported: Part, SpawnLocation, Folder, ForceField, Image, Mesh, Texture, Sound)",
                    class_name
                )))
            }
        };
        lua.create_userdata(Instance { entity: id }).map(LuaValue::UserData)
    })?)?;
    lua.globals().set("Instance", instance_class)?;
    let wait_for_child_impl: LuaFunction = lua
        .load(
            "return function(self, name, timeout)
            local waited = 0
            timeout = timeout or 5
            while waited < timeout do
                local child = self:FindFirstChild(name)
                if child then
                    return child
                end
                task.wait(0.1)
                waited = waited + 0.1
            end
            error('WaitForChild timed out: ' .. name, 0)
        end",
        )
        .eval()?;
    lua.globals()
        .set("__vertigo_waitforchild", wait_for_child_impl)?;
    Ok(())
}
