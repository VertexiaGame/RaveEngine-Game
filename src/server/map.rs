use crate::common::core::vrtx::VrtxFileState;
use crate::common::game::bricks::components::{
    Brick, BrickColor, BrickMaterial, BrickPhysics, BrickShape, BrickShapeComponent, BrickStuds,
};
use crate::common::game::lighting::LightingConfig;
use crate::common::net::components::NetworkTransform;
use crate::server::ServerSettings;
use bevy::prelude::*;
use lightyear::prelude::Replicate;

pub fn load_fallback_map(commands: &mut Commands) {
    commands.spawn((
        Transform::from_xyz(0.0, -0.14, 0.0).with_scale(Vec3::new(25.0, 1.0, 50.0)),
        Name::new("Baseplate"),
        Brick,
        BrickShapeComponent {
            shape: BrickShape::Block,
            disable_bevel: false,
        },
        BrickPhysics {
            enabled: false,
            bounciness: 0.3,
            player_can_collide: true,
            friction: 0.3,
            gravity_scale: 1.0,
            mass: 1.0,
        },
        BrickColor {
            color: Color::srgb(0.18, 0.38, 0.18),
        },
        BrickStuds::default(),
        BrickMaterial::default(),
        NetworkTransform {
            translation: Vec3::new(0.0, -0.14, 0.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::new(25.0, 1.0, 50.0),
            velocity: Vec3::ZERO,
            teleport_epoch: 0,
        },
        Replicate::default(),
    ));

    commands.spawn((
        Transform::from_xyz(0.0, 0.14, 0.0),
        Name::new("Part0"),
        Brick,
        BrickShapeComponent {
            shape: BrickShape::Block,
            disable_bevel: false,
        },
        BrickPhysics {
            enabled: true,
            bounciness: 0.3,
            player_can_collide: true,
            friction: 0.3,
            gravity_scale: 1.0,
            mass: 1.0,
        },
        BrickColor {
            color: Color::srgb(0.84, 0.24, 0.16),
        },
        BrickStuds::default(),
        BrickMaterial::default(),
        NetworkTransform {
            translation: Vec3::new(0.0, 0.14, 0.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            velocity: Vec3::ZERO,
            teleport_epoch: 0,
        },
        Replicate::default(),
    ));
}

pub fn load_map(mut commands: Commands, settings: Res<ServerSettings>, packs: Query<Entity, With<crate::common::game::tools::StarterPack>>) {
    let mut loaded = false;
    info!("Loading map: {}", settings.map_path);

    let starter_pack = packs.iter().next().unwrap_or_else(|| crate::common::game::tools::StarterPack::spawn(&mut commands).id());
    let loaded_state = VrtxFileState::load_from_file(&settings.map_path).ok();

    if let Some(state) = loaded_state {
        super::player::tools::load_tools(&mut commands, starter_pack, state.tools);
        commands.insert_resource(avian3d::prelude::Gravity(state.gravity));
        commands.insert_resource(LightingConfig::from(state.lighting));
        if state.settings.disable_all_bevels {
            commands.spawn((
                crate::common::net::components::ReplicatedDisableBevels,
                Replicate::default(),
            ));
        }
        if let Ok(mut shared) = crate::studio::tools::SHARED_PLAYERS_SERVICE.write() {
            *shared = crate::studio::tools::PlayersService {
                speed: state.players.speed,
                jump_power: state.players.jump_power,
                gravity: state.players.gravity,
                speed_response: state.players.speed_response,
                friction: state.players.friction,
                bounciness: state.players.bounciness,
            };
        }
        let mut named_entities =
            std::collections::HashMap::with_capacity(state.bricks.len() + state.meshes.len());
        let mut brick_entities = Vec::with_capacity(state.bricks.len());
        for brick in state.bricks {
            let name = brick.name.clone();
            let entity = spawn_brick_entity(&mut commands, brick);
            brick_entities.push(entity);
            named_entities.insert(name, entity);
        }
        let mut mesh_entities: Vec<(Entity, u32, Option<String>)> = Vec::with_capacity(state.meshes.len());
        for mesh in state.meshes {
            let mesh_asset_id = mesh.asset_id;
            let mesh_layers = if mesh.player_can_collide {
                avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF)
            } else {
                avian3d::prelude::CollisionLayers::from_bits(0b0100, 0xFFFF_FFFD)
            };
            let cmd = commands.spawn((
                mesh.transform,
                Name::new(mesh.name.clone()),
                crate::common::game::assets::components::Mesh {
                    asset_id: mesh.asset_id,
                    normalize: mesh.normalize,
                },
                crate::common::game::bricks::components::BrickPhysics {
                    enabled: mesh.physics_enabled,
                    bounciness: mesh.bounciness,
                    player_can_collide: mesh.player_can_collide,
                    friction: mesh.friction,
                    gravity_scale: mesh.gravity_scale,
                    mass: mesh.mass,
                },
                mesh_layers,
                NetworkTransform {
                    translation: mesh.transform.translation,
                    rotation: mesh.transform.rotation,
                    scale: mesh.transform.scale,
                    velocity: Vec3::ZERO,
                    teleport_epoch: 0,
                },
                Replicate::default(),
            ));
            let new_mesh_entity = cmd.id();
            crate::common::core::vrtx::VrtxDetector::spawn_all(&mesh.detectors, &mut commands, new_mesh_entity, true);
            named_entities.insert(mesh.name, new_mesh_entity);
            mesh_entities.push((new_mesh_entity, mesh_asset_id, mesh.parent_name));
        }
        let mut mesh_parents = std::collections::HashMap::new();
        for &(entity, _, ref parent_name) in &mesh_entities {
            let Some(&parent) = parent_name.as_ref().and_then(|name| named_entities.get(name))
            else {
                continue;
            };
            let ancestors = std::iter::successors(Some(parent), |ancestor| {
                mesh_parents.get(ancestor).copied()
            });
            if !ancestors.into_iter().any(|ancestor| ancestor == entity) {
                mesh_parents.insert(entity, parent);
                commands.entity(parent).add_child(entity);
            }
        }
        for image in state.images {
            let parent = image.resolve_parent(&brick_entities, &named_entities);
            let face = image
                .face
                .as_deref()
                .and_then(crate::common::game::assets::components::ImageFace::from_str);
            let cmd = commands.spawn((
                image.transform,
                Name::new(image.name),
                crate::common::game::assets::components::Image {
                    asset_id: image.asset_id,
                    face,
                },
                NetworkTransform {
                    translation: image.transform.translation,
                    rotation: image.transform.rotation,
                    scale: image.transform.scale,
                    velocity: Vec3::ZERO,
                    teleport_epoch: 0,
                },
                Replicate::default(),
            ));
            let new_image_entity = cmd.id();
            if let Some(parent) = parent {
                commands.entity(parent).add_child(new_image_entity);
            }
        }
        for script in state.scripts {
            let mut cmd = commands.spawn(Name::new(script.name));
            match script.script_type {
                0 => {
                    cmd.insert(crate::scripting::ecs::ServerScript {
                        code: script.code,
                        enabled: script.enabled,
                        started: false,
                        running_code: String::new(),
                    });
                }
                1 => {
                    cmd.insert((
                        crate::scripting::ecs::LocalScript {
                            code: script.code,
                            enabled: script.enabled,
                            started: false,
                            running_code: String::new(),
                        },
                        lightyear::prelude::Replicate::default(),
                    ));
                }
                _ => {
                    cmd.insert((
                        crate::scripting::ecs::ModuleScript { code: script.code },
                        lightyear::prelude::Replicate::default(),
                    ));
                }
            }
            let new_script_entity = cmd.id();
            if let Some(ref p_name) = script.parent_name {
                if let Some(&parent_entity) = named_entities.get(p_name) {
                    commands.entity(parent_entity).add_child(new_script_entity);
                }
            }
        }
        let mut textured_meshes =
            std::collections::HashSet::with_capacity(state.textures.len());
        for texture in state.textures {
            let parsed = crate::common::game::assets::components::Texture::parse_content_id(
                &texture.id_string,
            );
            let cmd = commands.spawn((
                Name::new(texture.name),
                crate::common::game::assets::components::Texture {
                    asset_id: parsed.map(|(id, _)| id).unwrap_or(0),
                    is_decal: parsed.map(|(_, decal)| decal).unwrap_or(false),
                },
                Replicate::default(),
            ));
            let new_texture_entity = cmd.id();
            if let Some(ref p_name) = texture.parent_name {
                if let Some(&parent_entity) = named_entities.get(p_name) {
                    commands.entity(parent_entity).add_child(new_texture_entity);
                    textured_meshes.insert(parent_entity);
                }
            }
        }
        for (mesh_entity, mesh_asset_id, _) in mesh_entities {
            if state.version < crate::common::core::vrtx::EXPLICIT_TEXTURES_VERSION
                && !textured_meshes.contains(&mesh_entity)
            {
                let texture_entity = commands
                    .spawn((
                        Name::new("Texture"),
                        crate::common::game::assets::components::Texture {
                            asset_id: mesh_asset_id,
                            is_decal: false,
                        },
                        Replicate::default(),
                    ))
                    .id();
                commands.entity(mesh_entity).add_child(texture_entity);
            }
        }
        for sound in state.sounds {
            let cmd = commands.spawn((
                sound.transform,
                Name::new(sound.name.clone()),
                crate::common::game::assets::components::Sound {
                    asset_id: sound.asset_id,
                    volume: crate::common::game::assets::components::Sound::clamp_volume(
                        sound.volume,
                    ),
                    speed: crate::common::game::assets::components::Sound::clamp_speed(
                        sound.speed,
                    ),
                    looped: sound.looped,
                    replicate_time: sound.replicate_time,
                    playing: sound.playing,
                    spatial: sound.spatial,
                    position: 0.0,
                },
                NetworkTransform {
                    translation: sound.transform.translation,
                    rotation: sound.transform.rotation,
                    scale: sound.transform.scale,
                    velocity: Vec3::ZERO,
                    teleport_epoch: 0,
                },
                Replicate::default(),
            ));
            let new_sound_entity = cmd.id();
            named_entities.insert(sound.name, new_sound_entity);
            if let Some(ref p_name) = sound.parent_name {
                if let Some(&parent_entity) = named_entities.get(p_name) {
                    commands.entity(parent_entity).add_child(new_sound_entity);
                }
            }
        }
        loaded = true;
        info!("Map loaded successfully");
    }

    if !loaded {
        info!("Failed to load map, spawning fallback map instead");
        load_fallback_map(&mut commands);
    }
}

pub fn spawn_brick_entity(
    commands: &mut Commands,
    brick: crate::common::core::vrtx::VrtxBrick,
) -> Entity {
    let mut entity = commands.spawn((
            brick.transform,
            Name::new(brick.name),
            Brick,
            BrickShapeComponent { shape: brick.shape, disable_bevel: brick.disable_bevel },
            BrickPhysics {
                enabled: brick.physics_enabled,
                bounciness: brick.bounciness,
                player_can_collide: brick.player_can_collide,
                friction: brick.friction,
                gravity_scale: brick.gravity_scale,
                mass: brick.mass,
            },
            BrickColor { color: brick.color },
            BrickStuds {
                enabled: brick.show_studs,
            },
            brick.material,
            NetworkTransform {
                translation: brick.transform.translation,
                rotation: brick.transform.rotation,
                scale: brick.transform.scale,
                velocity: Vec3::ZERO,
                teleport_epoch: 0,
            },
            Replicate::default(),
        ));
    if let Some(spawn_location) = brick.spawn_location {
        entity.insert((spawn_location, crate::server::player::spawn::MapSpawnLocation));
    }
    let entity = entity.id();
    crate::common::core::vrtx::VrtxDetector::spawn_all(&brick.detectors, commands, entity, true);
    entity
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::core::vrtx::{EXPLICIT_TEXTURES_VERSION, FORMAT_VERSION, VrtxImage, VrtxMesh, VrtxScript, VrtxSettings};
    use crate::scripting::testing::{eval, test_vm};

    #[test]
    fn texture_absence_is_preserved_in_current_maps() {
        use crate::common::game::assets::components::{Mesh, Texture};

        let directory = std::env::temp_dir();
        for version in [EXPLICIT_TEXTURES_VERSION - 1, EXPLICIT_TEXTURES_VERSION, FORMAT_VERSION] {
            let path = directory.join(format!("vrtx_texture_{}_{version}.vrtx", std::process::id()));
            let map_path = path.to_str().unwrap();
            let state = VrtxFileState {
                version,
                gravity: Vec3::ZERO,
                settings: VrtxSettings {
                    ssao: false,
                    bloom: false,
                    show_studs: false,
                    disable_all_bevels: false,
                },
                lighting: default(),
                players: default(),
                camera_transform: Transform::IDENTITY,
                tools: Vec::new(),
                bricks: Vec::new(),
                scripts: Vec::new(),
                images: Vec::new(),
                meshes: vec![VrtxMesh {
                    detectors: Vec::new(),
                    name: "Mesh".into(),
                    asset_id: 7,
                    normalize: false,
                    parent_name: None,
                    transform: Transform::IDENTITY,
                    physics_enabled: false,
                    bounciness: 0.0,
                    player_can_collide: true,
                    friction: 0.0,
                    gravity_scale: 1.0,
                    mass: 1.0,
                }],
                textures: Vec::new(),
                sounds: Vec::new(),
            };
            state.save_to_file(map_path).unwrap();
            let mut app = App::new();
            app.insert_resource(ServerSettings {
                map_path: map_path.into(),
                port: 0,
                bind_addr: std::net::Ipv4Addr::LOCALHOST.into(),
                netcode_key: [0; 32],
                protocol_id: 0,
                allow_unauthenticated: false,
            });
            app.add_systems(Startup, load_map);
            app.update();
            std::fs::remove_file(path).unwrap();

            let world = app.world_mut();
            let mesh = world.query_filtered::<Entity, With<Mesh>>().single(world).unwrap();
            let mut textures = world.query::<(&Texture, &ChildOf, &Replicate)>();
            if version >= EXPLICIT_TEXTURES_VERSION {
                assert_eq!(textures.iter(world).count(), 0);
            } else {
                let (texture, parent, _) = textures.single(world).unwrap();
                assert_eq!(texture.asset_id, 7);
                assert_eq!(parent.parent(), mesh);
            }
        }
    }

    #[test]
    fn loaded_mesh_keeps_its_difficulty_module() {
        let mut state = VrtxFileState {
            version: FORMAT_VERSION,
            gravity: Vec3::ZERO,
            settings: VrtxSettings {
                ssao: false,
                bloom: false,
                show_studs: false,
                disable_all_bevels: false,
            },
            lighting: default(),
            players: default(),
            camera_transform: Transform::IDENTITY,
            tools: Vec::new(),
            bricks: Vec::new(),
            scripts: vec![VrtxScript {
                name: "3".into(),
                script_type: 2,
                code: "return {}".into(),
                parent_name: Some("TeaPart".into()),
                enabled: true,
            }],
            images: vec![VrtxImage {
                name: "Label".into(),
                asset_id: 3,
                transform: Transform::IDENTITY,
                face: None,
                parent_name: Some("TeaPart".into()),
                parent_brick_index: None,
            }],
            meshes: vec![VrtxMesh {
                detectors: Vec::new(),
                name: "TeaPart".into(),
                asset_id: 1,
                normalize: false,
                parent_name: None,
                transform: Transform::IDENTITY,
                physics_enabled: false,
                bounciness: 0.0,
                player_can_collide: true,
                friction: 0.0,
                gravity_scale: 1.0,
                mass: 1.0,
            }],
            textures: Vec::new(),
            sounds: Vec::new(),
        };
        state.meshes.insert(
            0,
            VrtxMesh {
                detectors: Vec::new(),
                name: "Lid".into(),
                asset_id: 2,
                parent_name: Some("TeaPart".into()),
                ..state.meshes[0].clone()
            },
        );
        let path = std::env::temp_dir().join(format!(
            "vrtx_mesh_difficulty_{}.vrtx",
            std::process::id()
        ));
        let map_path = path.to_str().unwrap();
        state.save_to_file(map_path).unwrap();
        let mut app = App::new();
        app.insert_resource(ServerSettings {
            map_path: map_path.into(),
            port: 0,
            bind_addr: std::net::Ipv4Addr::LOCALHOST.into(),
            netcode_key: [0; 32],
            protocol_id: 0,
            allow_unauthenticated: false,
        });
        app.world_mut().spawn((Name::new("Workspace"), crate::scripting::ecs::WorkspaceRoot));
        app.add_systems(Startup, load_map);
        app.update();
        std::fs::remove_file(path).unwrap();
        let mut entities = app.world_mut().query::<(Entity, &Name, Option<&ChildOf>)>();
        let world = app.world();
        let tea = entities.iter(world).find(|(_, name, _)| name.as_str() == "TeaPart").unwrap().0;
        for expected in ["Lid", "Label"] {
            let (_, _, parent) = entities.iter(world).find(|(_, name, _)| name.as_str() == expected).unwrap();
            assert_eq!(parent.map(ChildOf::parent), Some(tea));
        }
        let vm = test_vm(app.world_mut());

        let delay: f64 = eval(
            &vm,
            r#"
            local tea = Workspace:FindFirstChild("TeaPart")
            local function readDiff()
                for _, child in ipairs(tea:GetChildren()) do
                    if child.ClassName == "ModuleScript" then
                        return tonumber(child.Name)
                    end
                end
            end
            return 6 / 10 / (readDiff() / 10)
            "#,
        );
        assert_eq!(delay, 2.0);
    }
}
