use crate::common::game::tools::Tool;
use avian3d::prelude::*;
use bevy::prelude::*;
use mlua::prelude::*;
use crate::scripting::userdata::cframe::CFrame;
use crate::scripting::userdata::color3::Color3;
use crate::scripting::userdata::vector3::Vector3;
use crate::common::game::bricks::components::{BrickShapeComponent, BrickColor, BrickMaterial, BrickPhysics};
use crate::common::game::physics::state::SurfaceVelocity;
use super::core::{Instance, class_name_of, to_studs};

crate::scripting::binding_names!(INSTANCE_FIELDS {
    pub(crate) NAME = "Name",
    pub(crate) CLASS_NAME = "ClassName",
});

fn numeric_asset_id(value: &LuaValue) -> Option<u32> {
    match value {
        LuaValue::Number(n) if (0.0..=f64::from(u32::MAX)).contains(n) && n.fract() == 0.0 => {
            Some(*n as u32)
        }
        LuaValue::Integer(i) => u32::try_from(*i).ok(),
        _ => None,
    }
}

pub(crate) fn try_get_property(
    lua: &Lua,
    this: &Instance,
    world: &mut World,
    key: &str,
) -> Option<LuaResult<LuaValue>> {
    match key {
        "Grip" if world.get::<Tool>(this.entity).is_some() => {
            let grip = world.get::<Tool>(this.entity)?.grip;
            Some(lua.create_userdata(CFrame { position: grip.translation / 0.28, rotation: grip.rotation }).map(LuaValue::UserData))
        }
        "Enabled" | "DisableStepPickup" if world.get::<Tool>(this.entity).is_some() => {
            let tool = world.get::<Tool>(this.entity)?;
            Some(Ok(LuaValue::Boolean(if key == "Enabled" { tool.enabled } else { tool.disable_step_pickup })))
        }
        NAME => Some(
            (|| -> LuaResult<LuaValue> {
                let name = world
                    .get::<Name>(this.entity)
                    .map(|n| n.as_str().to_string())
                    .unwrap_or_default();
                Ok(LuaValue::String(lua.create_string(&name)?))
            })(),
        ),
        CLASS_NAME => Some(
            (|| -> LuaResult<LuaValue> {
                Ok(LuaValue::String(
                    lua.create_string(class_name_of(world, this.entity))?,
                ))
            })(),
        ),
        "Position" => Some(
            (|| -> LuaResult<LuaValue> {
                let translation = world
                    .get::<Transform>(this.entity)
                    .map(|t| t.translation)
                    .unwrap_or_default();
                lua.create_userdata(Vector3(Vec3::new(
                    to_studs(translation.x),
                    to_studs(translation.y),
                    to_studs(translation.z),
                )))
                .map(LuaValue::UserData)
            })(),
        ),
        "Size" => Some(
            (|| -> LuaResult<LuaValue> {
                let scale = world
                    .get::<Transform>(this.entity)
                    .map(|t| t.scale)
                    .unwrap_or(Vec3::ONE);
                let base = world
                    .get::<BrickShapeComponent>(this.entity)
                    .map(|s| s.shape.base_size_studs())
                    .unwrap_or(crate::common::game::bricks::components::BrickShape::Block.base_size_studs());
                lua.create_userdata(Vector3(scale * base)).map(LuaValue::UserData)
            })(),
        ),
        "Shape" => Some(
            (|| -> LuaResult<LuaValue> {
                let shape = world
                    .get::<BrickShapeComponent>(this.entity)
                    .map(|s| s.shape.display_name())
                    .unwrap_or("Block");
                Ok(LuaValue::String(lua.create_string(shape)?))
            })(),
        ),
        "CFrame" => Some(
            (|| -> LuaResult<LuaValue> {
                let transform = world
                    .get::<Transform>(this.entity)
                    .cloned()
                    .unwrap_or_default();
                lua.create_userdata(CFrame {
                    position: Vec3::new(
                        to_studs(transform.translation.x),
                        to_studs(transform.translation.y),
                        to_studs(transform.translation.z),
                    ),
                    rotation: transform.rotation,
                })
                .map(LuaValue::UserData)
            })(),
        ),
        "Color" | "BrickColor" => Some(
            (|| -> LuaResult<LuaValue> {
                let color = world
                    .get::<BrickColor>(this.entity)
                    .map(|bc| bc.color)
                    .unwrap_or(Color::WHITE);
                lua.create_userdata(Color3(color)).map(LuaValue::UserData)
            })(),
        ),
        "Material" => Some(
            (|| -> LuaResult<LuaValue> {
                let material = world
                    .get::<BrickMaterial>(this.entity)
                    .copied()
                    .unwrap_or_default();
                Ok(LuaValue::String(
                    lua.create_string(material.display_name())?,
                ))
            })(),
        ),
        "Anchored" => Some(
            (|| -> LuaResult<LuaValue> {
                let phys = world.get::<BrickPhysics>(this.entity);
                let anchored = phys.map_or(true, |p| !p.enabled);
                Ok(LuaValue::Boolean(anchored))
            })(),
        ),
        "CanCollide" => Some(
            (|| -> LuaResult<LuaValue> {
                let phys = world.get::<BrickPhysics>(this.entity);
                let can_collide = phys.map_or(true, |p| p.player_can_collide);
                Ok(LuaValue::Boolean(can_collide))
            })(),
        ),
        "JumpPower" => Some(
            (|| -> LuaResult<LuaValue> {
                let jp = world
                    .get::<crate::common::net::components::Player>(this.entity)
                    .map(|p| to_studs(p.jump_power))
                    .unwrap_or(50.0);
                Ok(LuaValue::Number(jp as f64))
            })(),
        ),
        "Speed" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(sound) =
                    world.get::<crate::common::game::assets::components::Sound>(this.entity)
                {
                    return Ok(LuaValue::Number(sound.speed as f64));
                }
                let s = world
                    .get::<crate::common::net::components::Player>(this.entity)
                    .map(|p| to_studs(p.speed))
                    .unwrap_or(16.0);
                Ok(LuaValue::Number(s as f64))
            })(),
        ),
        "Volume" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(sound) =
                    world.get::<crate::common::game::assets::components::Sound>(this.entity)
                {
                    return Ok(LuaValue::Number(sound.volume as f64));
                }
                Ok(LuaValue::Nil)
            })(),
        ),
        "Looped" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(sound) =
                    world.get::<crate::common::game::assets::components::Sound>(this.entity)
                {
                    return Ok(LuaValue::Boolean(sound.looped));
                }
                Ok(LuaValue::Nil)
            })(),
        ),
        "ReplicateTimeToClients" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(sound) =
                    world.get::<crate::common::game::assets::components::Sound>(this.entity)
                {
                    return Ok(LuaValue::Boolean(sound.replicate_time));
                }
                Ok(LuaValue::Nil)
            })(),
        ),
        "Playing" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(sound) =
                    world.get::<crate::common::game::assets::components::Sound>(this.entity)
                {
                    return Ok(LuaValue::Boolean(sound.playing));
                }
                Ok(LuaValue::Nil)
            })(),
        ),
        "Spatial" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(sound) =
                    world.get::<crate::common::game::assets::components::Sound>(this.entity)
                {
                    return Ok(LuaValue::Boolean(sound.spatial));
                }
                Ok(LuaValue::Nil)
            })(),
        ),
        "Gravity" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(g) = world
                    .get::<crate::common::net::components::Player>(this.entity)
                    .map(|p| to_studs(p.gravity))
                {
                    return Ok(LuaValue::Number(g as f64));
                }
                let g = world
                    .get_resource::<avian3d::prelude::Gravity>()
                    .map(|g| -g.0.y / 0.28)
                    .unwrap_or(186.9);
                Ok(LuaValue::Number(g as f64))
            })(),
        ),
        "SpeedResponse" | "SpeedMode" => Some(
            (|| -> LuaResult<LuaValue> {
                let mode = world
                    .get::<crate::common::net::components::Player>(this.entity)
                    .map(|p| p.speed_response)
                    .unwrap_or_default();
                let s = match mode {
                    crate::common::game::movement::SpeedResponse::Linear => "Linear",
                    crate::common::game::movement::SpeedResponse::Exponential => {
                        "Exponential"
                    }
                };
                Ok(LuaValue::String(lua.create_string(s)?))
            })(),
        ),
        "Velocity" => Some(
            (|| -> LuaResult<LuaValue> {
                let vel = world
                    .get::<SurfaceVelocity>(this.entity)
                    .map(|v| v.0)
                    .or_else(|| world.get::<LinearVelocity>(this.entity).map(|v| v.0))
                    .unwrap_or(Vec3::ZERO);
                let vel = Vec3::new(to_studs(vel.x), to_studs(vel.y), to_studs(vel.z));
                lua.create_userdata(Vector3(vel)).map(LuaValue::UserData)
            })(),
        ),
        "ID" => Some(
            (|| -> LuaResult<LuaValue> {
                if let Some(texture) =
                    world.get::<crate::common::game::assets::components::Texture>(this.entity)
                {
                    return Ok(LuaValue::String(
                        lua.create_string(texture.as_content_id())?,
                    ));
                }
                if let Some(mesh) =
                    world.get::<crate::common::game::assets::components::Mesh>(this.entity)
                {
                    return Ok(LuaValue::String(
                        lua.create_string(format!("mesh/{}", mesh.asset_id))?,
                    ));
                }
                if let Some(sound) =
                    world.get::<crate::common::game::assets::components::Sound>(this.entity)
                {
                    return Ok(LuaValue::String(
                        lua.create_string(sound.as_content_id())?,
                    ));
                }
                let asset_id = world
                    .get::<crate::common::game::assets::components::Image>(this.entity)
                    .map(|img| img.asset_id)
                    .unwrap_or(0);
                Ok(LuaValue::String(
                    lua.create_string(format!("image/{asset_id}"))?,
                ))
            })(),
        ),
        "Face" => Some(
            (|| -> LuaResult<LuaValue> {
                let parent_is_brick = world
                    .get::<ChildOf>(this.entity)
                    .map(|co| co.parent())
                    .is_some_and(|parent| {
                        world
                            .get::<crate::common::game::bricks::components::Brick>(parent)
                            .is_some()
                    });
                if !parent_is_brick {
                    return Ok(LuaValue::Nil);
                }
                let face = world
                    .get::<crate::common::game::assets::components::Image>(this.entity)
                    .and_then(|img| img.face)
                    .unwrap_or(crate::common::game::assets::components::ImageFace::Front);
                Ok(LuaValue::String(lua.create_string(face.as_str())?))
            })(),
        ),
        _ => None,
    }
}

pub(crate) fn try_set_property(
    lua: &Lua,
    this: &Instance,
    world: &mut World,
    key: &str,
    value: LuaValue,
) -> Option<LuaResult<()>> {
    match key {
        "Grip" if world.get::<Tool>(this.entity).is_some() => Some((|| {
            let LuaValue::UserData(value) = value else { return Err(LuaError::runtime("Grip expects a CFrame")) };
            let grip = value.borrow::<CFrame>()?;
            if !grip.position.is_finite() || !grip.rotation.is_finite() || grip.rotation.length_squared() <= f32::EPSILON {
                return Err(LuaError::runtime("Grip expects a finite CFrame"));
            }
            world.get_mut::<Tool>(this.entity).unwrap().grip = Transform::from_translation(grip.position * 0.28)
                .with_rotation(grip.rotation.normalize());
            Ok(())
        })()),
        "Enabled" | "DisableStepPickup" if world.get::<Tool>(this.entity).is_some() => {
            Some(world.get_mut::<Tool>(this.entity).map(|mut tool| {
                let LuaValue::Boolean(flag) = value else { return Err(LuaError::runtime(format!("{key} expects a boolean"))) };
                if key == "Enabled" { tool.enabled = flag; } else { tool.disable_step_pickup = flag; }
                Ok(())
            })?)
        }
        NAME => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::String(s) = value {
                    let s_str = s.to_str()?.to_string();
                    world.entity_mut(this.entity).insert(Name::new(s_str));
                }
                Ok(())
            })(),
        ),
        "Position" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::UserData(ud) = value {
                    if let Ok(vec) = ud.borrow::<Vector3>() {
                        let destination = vec.0 * 0.28;
                        let destination = if destination.is_finite() {
                            destination
                        } else {
                            Vec3::ZERO
                        };

                        if world
                            .get::<crate::server::player::ServerMoveState>(this.entity)
                            .is_some()
                        {
                            crate::server::player::movement::teleport_player(
                                world,
                                this.entity,
                                destination,
                            );
                        } else if let Some(mut transform) = world.get_mut::<Transform>(this.entity) {
                            transform.translation = destination;
                        }
                    }
                }
                Ok(())
            })(),
        ),
        "Size" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::UserData(ud) = value {
                    if let Ok(vec) = ud.borrow::<Vector3>() {
                        let base = world
                            .get::<BrickShapeComponent>(this.entity)
                            .map(|s| s.shape.base_size_studs())
                            .unwrap_or(crate::common::game::bricks::components::BrickShape::Block.base_size_studs());
                        if let Some(mut transform) = world.get_mut::<Transform>(this.entity) {
                            transform.scale = (vec.0 / base).max(Vec3::splat(0.01));
                        }
                    }
                }
                Ok(())
            })(),
        ),
        "Shape" => Some(
            (|| -> LuaResult<()> {
                let shape_opt = match &value {
                    LuaValue::String(s) => s
                        .to_str()
                        .ok()
                        .and_then(|name| {
                            crate::common::game::bricks::components::BrickShape::from_name(
                                name.as_ref(),
                            )
                        }),
                    _ => None,
                };
                if let Some(shape) = shape_opt {
                    if let Some(mut comp) = world.get_mut::<BrickShapeComponent>(this.entity) {
                        comp.shape = shape;
                    } else {
                        world
                            .entity_mut(this.entity)
                            .insert(BrickShapeComponent { shape, disable_bevel: false });
                    }
                }
                Ok(())
            })(),
        ),
        "CFrame" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::UserData(ud) = value {
                    if let Ok(cf) = ud.borrow::<CFrame>() {
                        if let Some(mut transform) = world.get_mut::<Transform>(this.entity) {
                            let translation = cf.position * 0.28;
                            transform.translation = if translation.is_finite() { translation } else { Vec3::ZERO };
                            if !cf.rotation.is_finite() {
                                transform.rotation = Quat::IDENTITY;
                            } else {
                                transform.rotation = cf.rotation;
                            }
                        }
                    }
                }
                Ok(())
            })(),
        ),
        "Color" | "BrickColor" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::UserData(ud) = value {
                    if let Ok(col) = ud.borrow::<Color3>() {
                        if let Some(mut bc) = world.get_mut::<BrickColor>(this.entity) {
                            bc.color = col.0;
                        } else {
                            world.entity_mut(this.entity).insert(BrickColor { color: col.0 });
                        }
                    }
                }
                Ok(())
            })(),
        ),
        "Material" => Some(
            (|| -> LuaResult<()> {
                let material_opt = match &value {
                    LuaValue::String(s) => s
                        .to_str()
                        .ok()
                        .and_then(|name| BrickMaterial::from_name(name.as_ref())),
                    _ => None,
                };
                if let Some(material) = material_opt {
                    world.entity_mut(this.entity).insert(material);
                }
                Ok(())
            })(),
        ),
        "Anchored" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::Boolean(b) = value {
                    if let Some(mut phys) = world.get_mut::<BrickPhysics>(this.entity) {
                        phys.enabled = !b;
                    } else {
                        world.entity_mut(this.entity).insert(BrickPhysics {
                            enabled: !b,
                            ..default()
                        });
                    }
                    let mut entity = world.entity_mut(this.entity);
                    if !entity.contains::<crate::common::game::assets::components::Mesh>()
                        || entity.contains::<Collider>()
                    {
                        entity.insert(if b { RigidBody::Static } else { RigidBody::Dynamic });
                    }
                    if !b && let Some(velocity) = entity.take::<SurfaceVelocity>() {
                        entity.insert(LinearVelocity(velocity.0));
                    }
                }
                Ok(())
            })(),
        ),
        "CanCollide" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::Boolean(b) = value {
                    if let Some(mut phys) = world.get_mut::<BrickPhysics>(this.entity) {
                        phys.player_can_collide = b;
                    } else {
                        world.entity_mut(this.entity).insert(BrickPhysics {
                            player_can_collide: b,
                            ..default()
                        });
                    }
                    let player_can_collide = world.get::<BrickPhysics>(this.entity).map_or(true, |p| p.player_can_collide);
                    let layers = if player_can_collide {
                        CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF)
                    } else {
                        CollisionLayers::from_bits(0b0100, 0xFFFF_FFFD)
                    };
                    world.entity_mut(this.entity).insert(layers);
                }
                Ok(())
            })(),
        ),
        "JumpPower" => Some(
            (|| -> LuaResult<()> {
                let opt_val = match value {
                    LuaValue::Number(n) => Some(n),
                    LuaValue::Integer(i) => Some(i as f64),
                    _ => None,
                };
                if let Some(val) = opt_val {
                    if let Some(mut player) = world.get_mut::<crate::common::net::components::Player>(this.entity) {
                        player.jump_power = val as f32 * 0.28;
                    }
                }
                Ok(())
            })(),
        ),
        "Speed" => Some(
            (|| -> LuaResult<()> {
                let opt_val = match value {
                    LuaValue::Number(n) => Some(n),
                    LuaValue::Integer(i) => Some(i as f64),
                    _ => None,
                };
                if let Some(val) = opt_val {
                    if let Some(mut sound) = world.get_mut::<crate::common::game::assets::components::Sound>(this.entity) {
                        sound.speed = crate::common::game::assets::components::Sound::clamp_speed(val as f32);
                    } else if let Some(mut player) = world.get_mut::<crate::common::net::components::Player>(this.entity) {
                        player.speed = val as f32 * 0.28;
                    }
                }
                Ok(())
            })(),
        ),
        "Velocity" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::UserData(ud) = value {
                    if let Ok(vec) = ud.borrow::<Vector3>() {
                        let velocity = vec.0 * 0.28;
                        let velocity = if velocity.is_finite() { velocity } else { Vec3::ZERO };
                        if world.get::<BrickPhysics>(this.entity).is_some_and(|p| !p.enabled) {
                            world.entity_mut(this.entity).insert(SurfaceVelocity(velocity));
                        } else if let Some(mut vel) = world.get_mut::<LinearVelocity>(this.entity) {
                            vel.0 = velocity;
                        } else {
                            world.entity_mut(this.entity).insert(LinearVelocity(velocity));
                        }
                    }
                }
                Ok(())
            })(),
        ),
        "ID" => Some(
            (|| -> LuaResult<()> {
                if world.get::<crate::common::game::assets::components::Sound>(this.entity).is_some() {
                    let parsed: Option<u32> = match &value {
                        LuaValue::String(s) => {
                            crate::common::game::assets::components::Sound::parse_content_id(&s.to_string_lossy())
                        }
                        value => numeric_asset_id(value),
                    };
                    let Some(asset_id) = parsed else {
                        return Err(mlua::Error::RuntimeError(
                            "Sound.ID must be a number or a content id like \"sound/123\"".to_string(),
                        ));
                    };
                    if let Some(mut sound) = world.get_mut::<crate::common::game::assets::components::Sound>(this.entity) {
                        sound.asset_id = asset_id;
                        sound.position = 0.0;
                    }
                    return Ok(());
                }
                if world.get::<crate::common::game::assets::components::Texture>(this.entity).is_some() {
                    let parsed = match &value {
                        LuaValue::String(s) => {
                            crate::common::game::assets::components::Texture::parse_content_id(&s.to_string_lossy())
                        }
                        value => numeric_asset_id(value).map(|id| (id, true)),
                    };
                    let Some((asset_id, is_decal)) = parsed else {
                        return Err(mlua::Error::RuntimeError(
                            "Texture.ID must be a number or a content id like \"image/123\" or \"mesh/123\"".to_string(),
                        ));
                    };
                    if let Some(mut texture) = world.get_mut::<crate::common::game::assets::components::Texture>(this.entity) {
                        texture.asset_id = asset_id;
                        texture.is_decal = is_decal;
                    }
                    world.entity_mut(this.entity).remove::<crate::common::game::assets::components::TexturePixels>();
                    return Ok(());
                }
                let parsed: Option<(u32, bool)> = match &value {
                    LuaValue::String(s) => {
                        let s = s.to_string_lossy();
                        if let Some(rest) = s.strip_prefix("mesh/") {
                            rest.parse::<u32>().ok().map(|v| (v, true))
                        } else {
                            let stripped = s.strip_prefix("image/").unwrap_or(&s);
                            stripped.parse::<u32>().ok().map(|v| (v, false))
                        }
                    }
                    value => numeric_asset_id(value).map(|id| (id, false)),
                };
                let Some((asset_id, is_mesh)) = parsed else {
                    return Err(mlua::Error::RuntimeError(
                        "Image.ID must be a number or a content id like \"image/123\" or \"mesh/123\"".to_string(),
                    ));
                };
                if is_mesh {
                    let old_asset_id = world
                        .get::<crate::common::game::assets::components::Mesh>(this.entity)
                        .map(|m| m.asset_id);
                    let needs_texture = asset_id != 0 && old_asset_id.unwrap_or(0) == 0
                        && !crate::common::game::assets::has_texture_child(world, this.entity);
                    if needs_texture {
                        crate::scripting::vm::sandbox::try_spawn_entity(lua)?;
                    }
                    if let Some(mut mesh) = world.get_mut::<crate::common::game::assets::components::Mesh>(this.entity) {
                        mesh.asset_id = asset_id;
                    } else {
                        world.entity_mut(this.entity).insert(crate::common::game::assets::components::Mesh {
                            asset_id,
                            normalize: false,
                        });
                    }
                    if old_asset_id.is_none_or(|old| old != asset_id) {
                        if let Some(old) = old_asset_id {
                            crate::common::game::assets::follow_mesh_id_change(world, this.entity, old, asset_id);
                        }
                        if needs_texture {
                            crate::common::game::assets::ensure_texture_child_world(world, this.entity);
                        }
                    }
                } else if let Some(mut image) = world.get_mut::<crate::common::game::assets::components::Image>(this.entity) {
                    image.asset_id = asset_id;
                } else {
                    world.entity_mut(this.entity).insert(crate::common::game::assets::components::Image {
                        asset_id,
                        face: None,
                    });
                }
                Ok(())
            })(),
        ),
        "Face" => Some(
            (|| -> LuaResult<()> {
                let parent_is_brick = world.get::<ChildOf>(this.entity).map(|co| co.parent()).is_some_and(|parent| {
                    world.get::<crate::common::game::bricks::components::Brick>(parent).is_some()
                });
                if !parent_is_brick {
                    return Err(mlua::Error::RuntimeError(
                        "Image.Face can only be set when the Image is parented to a Part".to_string(),
                    ));
                }
                let face = match value {
                    LuaValue::Nil => None,
                    LuaValue::String(s) => {
                        let s_lower = s.to_string_lossy().to_lowercase();
                        let Some(face) = crate::common::game::assets::components::ImageFace::from_str(&s_lower) else {
                            return Err(mlua::Error::RuntimeError(format!(
                                "Invalid face '{}' (expected top, bottom, left, right, front or back)",
                                s.to_string_lossy()
                            )));
                        };
                        Some(face)
                    }
                    _ => {
                        return Err(mlua::Error::RuntimeError(
                            "Image.Face must be a string face name".to_string(),
                        ))
                    }
                };
                if let Some(mut image) = world.get_mut::<crate::common::game::assets::components::Image>(this.entity) {
                    image.face = face;
                } else {
                    world.entity_mut(this.entity).insert(crate::common::game::assets::components::Image {
                        asset_id: 0,
                        face,
                    });
                }
                Ok(())
            })(),
        ),
        "Volume" => Some(
            (|| -> LuaResult<()> {
                let opt_val = match value {
                    LuaValue::Number(n) => Some(n),
                    LuaValue::Integer(i) => Some(i as f64),
                    _ => None,
                };
                if let Some(val) = opt_val {
                    if let Some(mut sound) = world.get_mut::<crate::common::game::assets::components::Sound>(this.entity) {
                        sound.volume = crate::common::game::assets::components::Sound::clamp_volume(val as f32);
                    }
                }
                Ok(())
            })(),
        ),
        "Looped" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::Boolean(b) = value {
                    if let Some(mut sound) = world.get_mut::<crate::common::game::assets::components::Sound>(this.entity) {
                        sound.looped = b;
                    }
                }
                Ok(())
            })(),
        ),
        "ReplicateTimeToClients" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::Boolean(b) = value {
                    if let Some(mut sound) = world.get_mut::<crate::common::game::assets::components::Sound>(this.entity) {
                        sound.replicate_time = b;
                    }
                }
                Ok(())
            })(),
        ),
        "Playing" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::Boolean(b) = value {
                    if let Some(mut sound) = world.get_mut::<crate::common::game::assets::components::Sound>(this.entity) {
                        sound.playing = b;
                    }
                }
                Ok(())
            })(),
        ),
        "Spatial" => Some(
            (|| -> LuaResult<()> {
                if let LuaValue::Boolean(b) = value {
                    if let Some(mut sound) = world.get_mut::<crate::common::game::assets::components::Sound>(this.entity) {
                        sound.spatial = b;
                    }
                }
                Ok(())
            })(),
        ),
        "Gravity" => Some(
            (|| -> LuaResult<()> {
                let opt_val = match value {
                    LuaValue::Number(n) => Some(n),
                    LuaValue::Integer(i) => Some(i as f64),
                    _ => None,
                };
                if let Some(val) = opt_val {
                    if let Some(mut player) =
                        world.get_mut::<crate::common::net::components::Player>(this.entity)
                    {
                        player.gravity = val as f32 * 0.28;
                        world
                            .entity_mut(this.entity)
                            .insert(crate::common::net::components::PlayerGravityOverride);
                    } else if let Some(mut g) =
                        world.get_resource_mut::<avian3d::prelude::Gravity>()
                    {
                        g.0.y = -val as f32 * 0.28;
                    }
                }
                Ok(())
            })(),
        ),
        "SpeedResponse" | "SpeedMode" => Some(
            (|| -> LuaResult<()> {
                let mode = match &value {
                    LuaValue::String(s) => {
                        let lower = s.to_string_lossy().to_lowercase();
                        if lower.starts_with("exp") {
                            Some(crate::common::game::movement::SpeedResponse::Exponential)
                        } else if lower.starts_with("lin") {
                            Some(crate::common::game::movement::SpeedResponse::Linear)
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if let Some(mode) = mode {
                    if let Some(mut player) = world.get_mut::<crate::common::net::components::Player>(this.entity) {
                        player.speed_response = mode;
                    }
                }
                Ok(())
            })(),
        ),
        _ => None,
    }
}
