use crate::studio::ui::tool_objects;
use crate::common::game::bricks::components::{BrickShape, SpawnLocation};
use crate::common::game::bricks::data::spawn_brick;
use crate::studio::tools::ToolState;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;

use super::super::context_menu::{
    AddItem, AddParent, draw_add_items, selected_container, spawn_added_item,
};
use crate::studio::auth::StoredCredentials;
use crate::studio::ui::{
    UiQueries, UiResources, UiStateResources, assets::StudioTextures, components,
};

pub(super) fn transform_tools(
    ui: &mut egui::Ui,
    state: &mut UiStateResources,
    icons: &StudioTextures,
) {
    let current = *state.current_tool.get();
    for (tool, icon, label, shortcut) in [
        (
            ToolState::Move,
            icons.move_tex,
            "Move",
            "Move tool (1 or Ctrl+2)",
        ),
        (
            ToolState::Rotate,
            icons.rotate_tex,
            "Rotate",
            "Rotate tool (2, 4, or Ctrl+4)",
        ),
        (
            ToolState::Size,
            icons.scale_tex,
            "Scale",
            "Scale tool (3 or Ctrl+3)",
        ),
    ] {
        if components::toolbar_button(ui, icon, label, current == tool)
            .on_hover_text(shortcut)
            .clicked()
        {
            state.next_tool.set(if current == tool {
                ToolState::None
            } else {
                tool
            });
        }
    }
}

pub(super) fn play_controls(
    ui: &mut egui::Ui,
    res: &mut UiResources,
    state: &mut UiStateResources,
    queries: &mut UiQueries,
    icons: &StudioTextures,
    auth_creds: Option<&StoredCredentials>,
) {
    let commands = &mut res.commands;
    let materials = &mut res.materials;
    let studs_materials = &mut res.studs_materials;
    let physics_action_writer = &mut res.physics_action_writer;
    let lighting_config = &mut res.lighting_config;
    let gravity = &mut res.gravity;
    let players_service = &mut res.players_service;
    let workspace_studs = &mut res.workspace_studs;
    let brick_colors = &res.brick_colors;
    let mesh_cache = &res.mesh_cache;
    let physics_backups = &res.physics_backups;
    let physics_state = *res.physics_state;
    let explorer_query = &queries.explorer_query;
    let studs_query = &queries.studs_query;
    let brick_materials = &queries.brick_materials;
    let mesh_assets = &queries.mesh_asset_query;
    let images_query = &queries.image_entities_query;
    let texture_assets = &queries.texture_asset_query;
    let sound_assets = &queries.sound_asset_query;
    let spawn_locations = &queries.spawn_locations;
    let entities_query = &queries.entities_query;
    let graphics_settings = &mut state.graphics_settings;
    let playtest_state = &mut state.playtest_state;
    let playtest_backup = &mut state.playtest_backup;
    let selection = &mut *state.selection;
    let play_tex = icons.play_tex;
    let playc_tex = icons.playc_tex;
    let stopp_tex = icons.stopp_tex;

    let playtest_ukey = auth_creds
        .map(|c| c.ukey.clone())
        .filter(|ukey| !ukey.is_empty())
        .unwrap_or_else(|| "studio_play_local_key".to_string());
    let playtest_identity = auth_creds
        .filter(|c| !c.ukey.is_empty())
        .map(|c| crate::common::net::auth::PlaytestIdentity {
            ukey: c.ukey.clone(),
            uid: c.uid,
            username: c.username.clone(),
        })
        .unwrap_or_default();

    let is_playing = physics_state == crate::common::game::physics::PhysicsSimulationState::Running;
    let play_btn_tex = if is_playing { stopp_tex } else { play_tex };
    let play_btn_label = if is_playing { "Stop" } else { "Play" };

    if components::toolbar_button(ui, play_btn_tex, play_btn_label, is_playing).clicked() {
        if is_playing {
            physics_action_writer
                .write(crate::common::game::physics::PhysicsSimulationAction::Stop);
        } else {
            physics_action_writer
                .write(crate::common::game::physics::PhysicsSimulationAction::Play);
        }
    }

    let playtesting_active = playtest_state.active;
    let playc_btn_label = if playtesting_active {
        "Stop Playtest"
    } else {
        "Play in Studio"
    };
    let playc_btn_tex = if playtesting_active {
        stopp_tex
    } else {
        playc_tex
    };

    if components::toolbar_button(ui, playc_btn_tex, playc_btn_label, playtesting_active).clicked()
    {
        if playtesting_active {
            crate::studio::ui::playtest::stop_playtest(res, state, queries);
        } else {
            playtest_state.active = true;
            selection.entity = None;
            selection.entities.clear();
            selection.workspace_selected = false;
            selection.players_selected = false;
            selection.lighting_selected = false;

            crate::scripting::output::start_run("Playtest");

            if let Some(g) = gravity.as_ref() {
                playtest_backup.gravity = Some(g.0);
            } else {
                playtest_backup.gravity = None;
            }
            if let Some(ps) = players_service.as_ref() {
                playtest_backup.players_service = Some((**ps).clone());
            } else {
                playtest_backup.players_service = None;
            }

            let tools = tool_objects::snapshot(queries, brick_colors);
            playtest_backup.tools = tool_objects::capture_playtest_tools(queries, brick_colors, physics_backups);
            queries.tool_scene.despawn(commands);
            let mut backup_bricks = Vec::new();
            for (entity, _, _name, _, _, brick_opt, _, _, _, _, _, _) in entities_query.iter() {
                if brick_opt.is_some() && !queries.tool_scene.owns(entity) {
                    if let Some(mut data) = crate::common::game::bricks::data::capture_brick_data(
                        entity,
                        entities_query,
                        studs_query,
                        brick_colors,
                        brick_materials,
                        mesh_assets,
                        sound_assets,
                        texture_assets,
                        |_| None,
                        spawn_locations,
                        &queries.tool_scene.detectors,
                    ) {
                        if let Ok(backup) = physics_backups.get(entity) {
                            data.transform = backup.0;
                        }
                        data.retain_detector_children();
                        backup_bricks.push((entity, data));
                    }
                    commands.entity(entity).try_despawn();
                }
            }
            playtest_backup.bricks = backup_bricks;

            let mut backup_scripts = Vec::new();
            for (_entity, _name, child_of_opt, _, _, s_opt, l_opt, m_opt, _, _, _, _) in
                explorer_query.iter()
            {
                if queries.tool_scene.owns_script(_entity) { continue; }
                let mut script_type_opt = None;
                let mut code = String::new();
                let mut enabled = true;
                if let Some(s) = s_opt {
                    script_type_opt = Some(0);
                    code = s.code.clone();
                    enabled = s.enabled;
                } else if let Some(l) = l_opt {
                    script_type_opt = Some(1);
                    code = l.code.clone();
                    enabled = l.enabled;
                } else if let Some(m) = m_opt {
                    script_type_opt = Some(2);
                    code = m.code.clone();
                }
                if let Some(script_type) = script_type_opt {
                    let mut parent_name = None;
                    if let Some(child_of) = child_of_opt {
                        if let Ok((_, p_name, _, _, _, _, _, _, _, _, _, _)) =
                            explorer_query.get(child_of.parent())
                        {
                            parent_name = Some(p_name.to_string());
                        }
                    }
                    backup_scripts.push(crate::common::core::vrtx::VrtxScript {
                        name: _name.to_string(),
                        script_type,
                        code,
                        parent_name,
                        enabled,
                    });
                    commands.entity(_entity).try_despawn();
                }
            }
            playtest_backup.scripts = backup_scripts;

            let brick_indices: bevy::ecs::entity::EntityHashMap<_> = playtest_backup
                .bricks
                .iter()
                .enumerate()
                .map(|(index, (entity, _))| (*entity, index as u32))
                .collect();
            let mut backup_images = Vec::new();
            for (_entity, _name, child_of_opt, image_opt) in images_query.iter() {
                if let Some(image) = image_opt.filter(|_| !queries.tool_scene.owns(_entity)) {
                    let mut parent_name = None;
                    if let Some(child_of) = child_of_opt {
                        if let Ok((_, p_name, _, _)) = images_query.get(child_of.parent()) {
                            parent_name = Some(p_name.to_string());
                        }
                    }
                    let transform = entities_query
                        .get(_entity)
                        .map(|(_, t, _, _, _, _, _, _, _, _, _, _)| *t)
                        .unwrap_or_default();
                    backup_images.push(crate::common::core::vrtx::VrtxImage {
                        name: _name.to_string(),
                        asset_id: image.asset_id,
                        face: image.face.as_ref().map(|f| f.as_str().to_string()),
                        parent_name,
                        parent_brick_index: child_of_opt
                            .and_then(|parent| brick_indices.get(&parent.parent()).copied()),
                        transform,
                    });
                    commands.entity(_entity).try_despawn();
                }
            }
            playtest_backup.images = backup_images;

            let mut backup_meshes = Vec::new();
            for (_entity, _name, child_of_opt, _, _, _, _, _, _, _, mesh_opt, _) in
                explorer_query.iter()
            {
                if let Some(mesh) = mesh_opt.filter(|_| !queries.tool_scene.owns(_entity)) {
                    let mut parent_name = None;
                    if let Some(child_of) = child_of_opt {
                        if let Ok((_, p_name, _, _, _, _, _, _, _, _, _, _)) =
                            explorer_query.get(child_of.parent())
                        {
                            parent_name = Some(p_name.to_string());
                        }
                    }
                    let transform = physics_backups
                        .get(_entity)
                        .map(|backup| backup.0)
                        .or_else(|_| {
                            entities_query
                                .get(_entity)
                                .map(|(_, t, _, _, _, _, _, _, _, _, _, _)| *t)
                        })
                        .unwrap_or_default();
                    let (
                        physics_enabled,
                        bounciness,
                        player_can_collide,
                        friction,
                        gravity_scale,
                        mass,
                    ) = entities_query
                        .get(_entity)
                        .map(|(_, _, _, _, _, _, _, _, _, _, _, phys_opt)| {
                            if let Some(phys) = phys_opt {
                                (
                                    phys.enabled,
                                    phys.bounciness,
                                    phys.player_can_collide,
                                    phys.friction,
                                    phys.gravity_scale,
                                    phys.mass,
                                )
                            } else {
                                (true, 0.3, true, 0.3, 1.0, 1.0)
                            }
                        })
                        .unwrap_or((true, 0.3, true, 0.3, 1.0, 1.0));
                    backup_meshes.push(crate::studio::ui::resources::PlaytestMesh {
                        entity: _entity,
                        parent: child_of_opt.map(ChildOf::parent),
                        data: crate::common::core::vrtx::VrtxMesh {
                            detectors: queries.tool_scene.snapshot_detectors(_entity),
                            name: _name.to_string(),
                            asset_id: mesh.asset_id,
                            normalize: mesh.normalize,
                            parent_name,
                            transform,
                            physics_enabled,
                            bounciness,
                            player_can_collide,
                            friction,
                            gravity_scale,
                            mass,
                        },
                    });
                    commands.entity(_entity).try_despawn();
                }
            }
            playtest_backup.meshes = backup_meshes;

            let mut backup_textures = Vec::new();
            for (_entity, _name, child_of_opt, _, _, _, _, _, _, texture_opt, _, _) in
                explorer_query.iter()
            {
                if let Some(texture) = texture_opt.filter(|_| !queries.tool_scene.owns(_entity)) {
                    let mut parent_name = None;
                    if let Some(child_of) = child_of_opt {
                        if let Ok((_, p_name, _, _, _, _, _, _, _, _, _, _)) =
                            explorer_query.get(child_of.parent())
                        {
                            parent_name = Some(p_name.to_string());
                        }
                    }
                    backup_textures.push(crate::common::core::vrtx::VrtxTexture {
                        name: _name.to_string(),
                        id_string: texture.as_content_id(),
                        parent_name,
                    });
                    commands.entity(_entity).try_despawn();
                }
            }
            playtest_backup.textures = backup_textures;
            let mut backup_sounds = Vec::new();
            for (_entity, _name, child_of_opt, _, _, _, _, _, _, _, _, sound_opt) in
                explorer_query.iter()
            {
                if let Some(sound) = sound_opt.filter(|_| !queries.tool_scene.owns(_entity)) {
                    let mut parent_name = None;
                    if let Some(child_of) = child_of_opt {
                        if let Ok((_, p_name, _, _, _, _, _, _, _, _, _, _)) =
                            explorer_query.get(child_of.parent())
                        {
                            parent_name = Some(p_name.to_string());
                        }
                    }
                    let transform = entities_query
                        .get(_entity)
                        .map(|(_, t, _, _, _, _, _, _, _, _, _, _)| *t)
                        .unwrap_or_default();
                    backup_sounds.push(crate::common::core::vrtx::VrtxSound {
                        name: _name.to_string(),
                        asset_id: sound.asset_id,
                        volume: sound.volume,
                        speed: sound.speed,
                        looped: sound.looped,
                        replicate_time: sound.replicate_time,
                        playing: sound.playing,
                        spatial: sound.spatial,
                        parent_name,
                        transform,
                    });
                    commands.entity(_entity).try_despawn();
                }
            }
            playtest_backup.sounds = backup_sounds;

            let temp_map_path = "temp_play.vrtx".to_string();
            let players = if let Some(ps) = players_service.as_ref() {
                crate::common::core::vrtx::VrtxPlayers {
                    speed: ps.speed,
                    jump_power: ps.jump_power,
                    gravity: ps.gravity,
                    speed_response: ps.speed_response,
                    friction: ps.friction,
                    bounciness: ps.bounciness,
                }
            } else {
                crate::common::core::vrtx::VrtxPlayers::default()
            };
            let state = crate::common::core::vrtx::VrtxFileState {
                version: crate::common::core::vrtx::FORMAT_VERSION,
                gravity: Vec3::new(0.0, -186.9 * 0.28, 0.0),
                settings: crate::common::core::vrtx::VrtxSettings {
                    ssao: graphics_settings.ssao,
                    bloom: graphics_settings.bloom,
                    show_studs: workspace_studs.enabled,
                    disable_all_bevels: res.workspace_bevels.0,
                },
                lighting: crate::common::core::vrtx::VrtxLighting::from(&**lighting_config),
                players,
                camera_transform: Transform::IDENTITY,
                tools,
                bricks: playtest_backup
                    .bricks
                    .iter()
                    .map(|(_, b)| {
                        let mut current_color = Color::Srgba(Srgba::new(0.84, 0.24, 0.16, 1.0));
                        if let Some(ref studs_material_handle) = b.studs_material {
                            if let Some(mat) = studs_materials.get(&studs_material_handle.0) {
                                current_color = mat.base.base_color;
                            }
                        } else if let Some(ref mat_handle) = b.standard_material {
                            if let Some(mat) = materials.get(&mat_handle.0) {
                                current_color = mat.base.base_color;
                            }
                        }
                        let (
                            physics_enabled,
                            bounciness,
                            player_can_collide,
                            friction,
                            gravity_scale,
                            mass,
                        ) = if let Some(phys) = b.physics {
                            (
                                phys.enabled,
                                phys.bounciness,
                                phys.player_can_collide,
                                phys.friction,
                                phys.gravity_scale,
                                phys.mass,
                            )
                        } else {
                            (true, 0.3, true, 0.3, 1.0, 1.0)
                        };
                        crate::common::core::vrtx::VrtxBrick {
                            detectors: b.snapshot_detectors(),
                            name: b.name.clone(),
                            transform: b.export_transform(),
                            shape: b.shape,
                            spawn_location: b.spawn_location,
                            color: current_color,
                            physics_enabled,
                            bounciness,
                            player_can_collide,
                            friction,
                            gravity_scale,
                            mass,
                            show_studs: b.studs,
                            disable_bevel: b.disable_bevel,
                            material: b.material,
                        }
                    })
                    .collect(),
                scripts: playtest_backup.scripts.clone(),
                images: playtest_backup.images.clone(),
                meshes: playtest_backup
                    .meshes
                    .iter()
                    .map(|mesh| mesh.data.clone())
                    .collect(),
                textures: playtest_backup.textures.clone(),
                sounds: playtest_backup.sounds.clone(),
            };

            if state.save_to_file(&temp_map_path).is_ok() {
                crate::app::server::bootstrap::begin_playtest_server_epoch();
                let playtest_port = crate::app::server::bootstrap::pick_free_playtest_port();

                let playtest_key: [u8; 32] = rand::random();
                let playtest_protocol_id: u64 = rand::random();

                let server_app = crate::app::server::bootstrap::RaveServerApp::new(
                    crate::app::server::config::ServerAppConfig {
                        port: playtest_port,
                        map_path: temp_map_path,
                        bind_addr: std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
                        netcode_key: playtest_key,
                        protocol_id: playtest_protocol_id,
                        allow_unauthenticated: true,
                        playtest_identity: playtest_identity.clone(),
                    },
                )
                .with_playtest_mesh_assets(mesh_cache);
                std::thread::spawn(move || {
                    server_app.run();
                });

                std::thread::sleep(std::time::Duration::from_millis(100));

                let server_addr = std::net::SocketAddr::new(
                    std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 1)),
                    playtest_port,
                );
                let client_id = rand::random::<u64>();

                commands.insert_resource(crate::client::LocalClientId(client_id));
                commands.insert_resource(crate::client::ClientUkey(playtest_ukey.clone()));

                let auth = lightyear::prelude::Authentication::Manual {
                    server_addr,
                    client_id,
                    private_key: playtest_key,
                    protocol_id: playtest_protocol_id,
                };

                let netcode_config = lightyear::prelude::client::NetcodeConfig {
                    client_timeout_secs: 15,
                    ..default()
                };

                let client_entity = commands
                    .spawn((
                        lightyear::prelude::client::Client::default(),
                        lightyear::prelude::Transport::new(
                            lightyear::prelude::PriorityConfig::default(),
                        ),
                        lightyear::prelude::UdpIo::default(),
                        lightyear::prelude::client::NetcodeClient::new(auth, netcode_config)
                            .unwrap(),
                        lightyear::prelude::LocalAddr(std::net::SocketAddr::new(
                            std::net::IpAddr::V4(std::net::Ipv4Addr::new(0, 0, 0, 0)),
                            0,
                        )),
                        lightyear::prelude::PeerAddr(server_addr),
                        crate::studio::ui::resources::InEditorPlaytestClient,
                    ))
                    .id();

                commands.trigger(lightyear::prelude::client::Connect {
                    entity: client_entity,
                });
            }
        }
    }
}

fn part_insert_position(camera: Option<&Transform>) -> Vec3 {
    let resting_y = 0.5 * 0.28;
    let Some(camera) = camera else {
        return Vec3::Y * resting_y;
    };
    let forward = camera.forward();
    if forward.y.abs() > 0.001 {
        let distance = (resting_y - camera.translation.y) / forward.y;
        let position = camera.translation + forward * distance;
        if distance > 0.0 && distance < 100.0 && position.x.abs() <= 25.0 && position.z.abs() <= 25.0 {
            return position;
        }
    }
    camera.translation + forward * (10.0 * 0.28)
}

pub(super) fn insert_palette(
    add_btn: &egui::Response,
    res: &mut UiResources,
    state: &mut UiStateResources,
    queries: &mut UiQueries,
    icons: &StudioTextures,
    auth_creds: Option<&StoredCredentials>,
) {
    let camera_transform = queries.camera_transform_query.iter().next().map(|t| *t);
    let selection = &mut *state.selection;
    let container = selected_container(&queries.tool_scene, selection);
    let selected_part = selection.entity.and_then(|entity| {
        let (_, _, _, _, _, brick, shape, ..) = queries.entities_query.get(entity).ok()?;
        (brick.is_some() || queries.mesh_asset_query.contains(entity)).then_some(AddParent::Part {
            accepts_decal: brick.is_some()
                && shape.is_some_and(|shape| shape.shape == BrickShape::Block),
        })
    });
    let parent = if let Some((parent, entity)) = container {
        if parent == AddParent::Tool && selection.entity != Some(entity) && selected_part.is_some() {
            AddParent::ToolPart
        } else {
            parent
        }
    } else if selection.players_selected || selection.lighting_selected {
        AddParent::OtherService
    } else {
        selected_part.unwrap_or(AddParent::Workspace)
    };
    egui::Popup::menu(add_btn)
        .width(205.0)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let Some(item) = draw_add_items(ui, parent, auth_creds.is_some(), icons) else {
                return;
            };
            let commands = &mut res.commands;
            let history = &mut res.history;
            let count = &mut res.count;
            let studs_enabled = res.workspace_studs.enabled;
            let target = match item {
                AddItem::Decal | AddItem::Texture | AddItem::Detector(_) => {
                    selection.entity.map(|entity| (parent, entity))
                }
                _ => container,
            };
            if let Some((parent, entity)) = target {
                spawn_added_item(
                    ui, commands, history, selection, parent, Some(entity),
                    &GlobalTransform::IDENTITY, BrickShape::Block, count, studs_enabled, item,
                );
                return;
            }

            match item {
                AddItem::Tool => {
                    let position = part_insert_position(camera_transform.as_ref());
                    tool_objects::insert_tool(commands, history, selection, None, position);
                }
                AddItem::Part(shape, is_spawn) => {
                    let meshes = &mut res.meshes;
                    let studs_materials = &mut res.studs_materials;
                    let studs_assets = &res.studs_assets;
                    let snap_config = &res.snap_config;
                    let mut spawn_pos = part_insert_position(camera_transform.as_ref());

                    let scale = if is_spawn { SpawnLocation::SIZE_SCALE } else { Vec3::ONE };
                    if snap_config.enabled && snap_config.distance > 0.0 {
                        let snap_interval = snap_config.distance * 0.28;
                        let half_ext = shape.base_half_extents_world() * scale;
                        spawn_pos.x = ((spawn_pos.x - half_ext.x) / snap_interval).round() * snap_interval + half_ext.x;
                        spawn_pos.z = ((spawn_pos.z - half_ext.z) / snap_interval).round() * snap_interval + half_ext.x;
                        spawn_pos.y = ((spawn_pos.y - half_ext.y) / snap_interval).round() * snap_interval + half_ext.y;
                        if spawn_pos.y < half_ext.y {
                            spawn_pos.y = half_ext.y;
                        }
                    }

                    let new_entity = spawn_brick(commands, meshes, studs_materials, studs_assets, count, spawn_pos, shape);

                    commands.entity(new_entity).insert(crate::common::game::bricks::components::BrickStuds { enabled: studs_enabled });

                    let (default_name, color) = if is_spawn {
                        ("SpawnLocation".to_owned(), Color::srgb(0.82, 0.84, 0.88))
                    } else {
                        (format!("{}{}", shape.default_name_prefix(), count.count - 1), Color::srgb(0.84, 0.24, 0.16))
                    };
                    let transform = Transform::from_translation(spawn_pos).with_scale(scale);
                    let spawn_location = is_spawn.then(SpawnLocation::default);
                    if let Some(spawn_location) = spawn_location {
                        commands.entity(new_entity).insert((
                            spawn_location, transform, Name::new(default_name.clone()),
                            crate::common::game::bricks::components::BrickColor { color },
                        ));
                        selection.entity = Some(new_entity);
                        selection.entities = vec![new_entity];
                        selection.workspace_selected = false;
                        selection.players_selected = false;
                        selection.lighting_selected = false;
                    }

                    let default_mesh = match shape {
                        BrickShape::Block => Some(Mesh3d(meshes.add(crate::common::game::bricks::block_brick_mesh(Vec3::ONE)))),
                        BrickShape::Sphere => Some(Mesh3d(meshes.add(Sphere::new(1.0 * 0.28)))),
                        BrickShape::Cylinder => Some(Mesh3d(meshes.add(crate::common::game::bricks::cylinder_brick_mesh()))),
                        BrickShape::Wedge => Some(Mesh3d(meshes.add(crate::common::game::bricks::wedge_brick_mesh()))),
                        BrickShape::CornerWedge => Some(Mesh3d(meshes.add(crate::common::game::bricks::corner_wedge_brick_mesh()))),
                    };

                    let data = crate::common::game::bricks::data::BrickData {
                        detectors: Vec::new(),
                        detector: None,
                        server_script: None,
                        tool: None,
                        owned_children: Vec::new(),
                        global_transform: None,
                        spawn_location,
                        texture: None,
                        image: None,
                        visual_children: Vec::new(),
                        transform,
                        name: default_name,
                        is_brick: true,
                        shape,
                        mesh: default_mesh,
                        mesh_asset: None,
                        sound_asset: None,
                        standard_material: None,
                        studs_material: Some(MeshMaterial3d(studs_materials.add(ExtendedMaterial {
                            base: StandardMaterial {
                                base_color: color,
                                perceptual_roughness: 0.95,
                                reflectance: 0.1,
                                ..default()
                            },
                            extension: crate::common::game::bricks::studs::StudsExtension::from_assets(studs_assets, crate::common::game::bricks::studs_style_for_shape(shape)),
                        }))),
                        parent: None,
                        physics: Some(crate::common::game::bricks::components::BrickPhysics::default()),
                        studs: studs_enabled,
                        disable_bevel: false,
                        color: Some(color),
                        material: crate::common::game::bricks::components::BrickMaterial::SmoothPlastic,
                    };

                    history.push_command(crate::studio::tools::UndoCommand::Spawn {
                        entity: new_entity,
                        data,
                    });
                }
                AddItem::Script(kind) => {
                    kind.spawn(commands, selection.entity);
                }
                AddItem::Image | AddItem::Mesh | AddItem::Sound => {
                    let transform = asset_insert_transform(camera_transform.as_ref());
                    let mut entity = commands.spawn((transform, Pickable::default(), Visibility::Visible));
                    match item {
                        AddItem::Image => {
                            entity.insert((
                                Name::new("Image"),
                                transform.with_scale(Vec3::new(0.56, 0.56, 0.001)),
                                crate::common::game::assets::components::Image::default(),
                            ));
                        }
                        AddItem::Mesh => {
                            entity.insert((
                                Name::new("Mesh"),
                                crate::common::game::assets::components::Mesh::default(),
                                crate::common::game::bricks::components::BrickPhysics::default(),
                                avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
                            ));
                        }
                        AddItem::Sound => {
                            entity.insert((
                                Name::new("Sound"),
                                crate::common::game::assets::components::Sound::default(),
                            ));
                        }
                        _ => unreachable!(),
                    }
                    if !matches!(item, AddItem::Image) && let Some(parent) = selection.entity {
                        entity.insert(ChildOf(parent));
                    }
                }
                AddItem::Decal | AddItem::Texture | AddItem::Detector(_) => unreachable!(),
            }
            ui.close();
        });
}

fn asset_insert_transform(camera: Option<&Transform>) -> Transform {
    let resting_y = 0.001;
    let Some(camera) = camera else {
        return Transform::from_xyz(0.0, resting_y, 0.0);
    };
    let forward = camera.forward();
    let mut position = camera.translation + forward * (10.0 * 0.28);
    if forward.y.abs() > 0.001 {
        let distance = (resting_y - camera.translation.y) / forward.y;
        let hit = camera.translation + forward * distance;
        if distance > 0.0 && hit.x.abs() <= 25.0 && hit.z.abs() <= 25.0 {
            position = hit;
        }
    }
    Transform::from_translation(position)
        .with_rotation(Quat::from_rotation_y(f32::atan2(forward.x, forward.z)))
}
