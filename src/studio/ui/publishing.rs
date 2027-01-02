use crate::studio::ui::tool_objects;
use super::{UiQueries, UiResources, UiStateResources};
use crate::studio::auth::StoredCredentials;
use bevy::prelude::*;
use bevy_egui::egui;

pub(super) fn draw_publishing(
    ctx: &egui::Context,
    ui_res: &UiResources,
    ui_state: &mut UiStateResources,
    queries: &UiQueries,
    studio_auth_creds: Option<&StoredCredentials>,
) {
    if !ui_state.publish_window.open {
        ui_state.publish_window.poll();
    }
    if ui_state.publish_window.open {
        let publish_ukey = studio_auth_creds
            .map(|c| c.ukey.clone())
            .unwrap_or_default();
        if publish_ukey.is_empty() {
            ui_state.publish_window.open = false;
        } else {
            let publish_base = ui_state.publish_window.editing_base();
            let publish_request = crate::studio::publish::draw_publish_window(
                ctx,
                &mut *ui_state.publish_window,
                &publish_base,
                &publish_ukey,
            );
            if let Some(req) = publish_request {
                let build_result: Result<Vec<u8>, String> = (|| {
                    let mut bricks_data = Vec::new();
                    let mut brick_indices = bevy::ecs::entity::EntityHashMap::default();
                    for (
                        entity,
                        transform,
                        name,
                        parent,
                        _,
                        brick_opt,
                        shape_opt,
                        global,
                        _,
                        mat_opt,
                        studs_mat_opt,
                        phys_opt,
                    ) in queries.entities_query.iter()
                    {
                        if brick_opt.is_some() && !queries.tool_scene.owns(entity) {
                            let shape = shape_opt.as_ref().map(|s| s.shape).unwrap_or(
                                crate::common::game::bricks::components::BrickShape::Block,
                            );
                            let mut current_color = Color::Srgba(Srgba::new(0.84, 0.24, 0.16, 1.0));
                            if let Some(studs_mat_handle) = studs_mat_opt {
                                if let Some(mat) = ui_res.studs_materials.get(&studs_mat_handle.0) {
                                    current_color = mat.base.base_color;
                                }
                            } else if let Some(mat_handle) = mat_opt {
                                if let Some(mat) = ui_res.materials.get(&mat_handle.0) {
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
                            ) = if let Some(phys) = phys_opt {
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
                            let spawn_location = queries.spawn_locations.get(entity).ok().copied();
                            brick_indices.insert(entity, bricks_data.len() as u32);
                            bricks_data.push(crate::common::core::vrtx::VrtxBrick {
                                detectors: queries.tool_scene.snapshot_detectors(entity),
                                spawn_location,
                                name: name.to_string(),
                                transform: if spawn_location.is_some() && parent.is_some() {
                                    global.compute_transform()
                                } else {
                                    *transform
                                },
                                shape,
                                color: current_color,
                                physics_enabled,
                                bounciness,
                                player_can_collide,
                                friction,
                                gravity_scale,
                                mass,
                                show_studs: queries.studs_query.get(entity).map(|s| s.enabled).unwrap_or(true),
                                disable_bevel: shape_opt.is_some_and(|shape| shape.disable_bevel),
                                material: queries.brick_materials.get(entity).copied().unwrap_or(crate::common::game::bricks::components::BrickMaterial::SmoothPlastic),
                            });
                        }
                    }
                    let mut scripts_data = Vec::new();
                    for (_entity, name, child_of_opt, _, _, s_opt, l_opt, m_opt, _, _, _, _) in
                        queries.explorer_query.iter()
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
                                    queries.explorer_query.get(child_of.parent())
                                {
                                    parent_name = Some(p_name.to_string());
                                }
                            }
                            scripts_data.push(crate::common::core::vrtx::VrtxScript {
                                name: name.to_string(),
                                script_type,
                                code,
                                parent_name,
                                enabled,
                            });
                        }
                    }
                    let mut images_data = Vec::new();
                    for (_entity, name, child_of_opt, image_opt) in
                        queries.image_entities_query.iter()
                    {
                        if let Some(image) = image_opt {
                            let mut parent_name = None;
                            if let Some(child_of) = child_of_opt {
                                if let Ok((_, p_name, _, _)) =
                                    queries.image_entities_query.get(child_of.parent())
                                {
                                    parent_name = Some(p_name.to_string());
                                }
                            }
                            let transform = queries
                                .entities_query
                                .get(_entity)
                                .map(|(_, t, _, _, _, _, _, _, _, _, _, _)| *t)
                                .unwrap_or_default();
                            images_data.push(crate::common::core::vrtx::VrtxImage {
                                name: name.to_string(),
                                asset_id: image.asset_id,
                                face: image.face.as_ref().map(|f| f.as_str().to_string()),
                                parent_name,
                                parent_brick_index: child_of_opt
                                    .and_then(|parent| brick_indices.get(&parent.parent()).copied()),
                                transform,
                            });
                        }
                    }
                    let mut meshes_data = Vec::new();
                    for (_entity, name, child_of_opt, _, _, _, _, _, _, _, mesh_opt, _) in
                        queries.explorer_query.iter()
                    {
                        if let Some(mesh) = mesh_opt.filter(|_| !queries.tool_scene.owns(_entity)) {
                            let mut parent_name = None;
                            if let Some(child_of) = child_of_opt {
                                if let Ok((_, p_name, _, _, _, _, _, _, _, _, _, _)) =
                                    queries.explorer_query.get(child_of.parent())
                                {
                                    parent_name = Some(p_name.to_string());
                                }
                            }
                            let transform = queries
                                .entities_query
                                .get(_entity)
                                .map(|(_, t, _, _, _, _, _, _, _, _, _, _)| *t)
                                .unwrap_or_default();
                            let (
                                physics_enabled,
                                bounciness,
                                player_can_collide,
                                friction,
                                gravity_scale,
                                mass,
                            ) = queries
                                .entities_query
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
                            meshes_data.push(crate::common::core::vrtx::VrtxMesh {
                                detectors: queries.tool_scene.snapshot_detectors(_entity),
                                name: name.to_string(),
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
                            });
                        }
                    }
                    let mut textures_data = Vec::new();
                    for (_entity, name, child_of_opt, _, _, _, _, _, _, texture_opt, _, _) in
                        queries.explorer_query.iter()
                    {
                        if let Some(texture) = texture_opt {
                            let mut parent_name = None;
                            if let Some(child_of) = child_of_opt {
                                if let Ok((_, p_name, _, _, _, _, _, _, _, _, _, _)) =
                                    queries.explorer_query.get(child_of.parent())
                                {
                                    parent_name = Some(p_name.to_string());
                                }
                            }
                            textures_data.push(crate::common::core::vrtx::VrtxTexture {
                                name: name.to_string(),
                                id_string: texture.as_content_id(),
                                parent_name,
                            });
                        }
                    }
                    let mut sounds_data = Vec::new();
                    for (_entity, name, child_of_opt, _, _, _, _, _, _, _, _, sound_opt) in
                        queries.explorer_query.iter()
                    {
                        if let Some(sound) = sound_opt {
                            let mut parent_name = None;
                            if let Some(child_of) = child_of_opt {
                                if let Ok((_, p_name, _, _, _, _, _, _, _, _, _, _)) =
                                    queries.explorer_query.get(child_of.parent())
                                {
                                    parent_name = Some(p_name.to_string());
                                }
                            }
                            let transform = queries
                                .entities_query
                                .get(_entity)
                                .map(|(_, t, _, _, _, _, _, _, _, _, _, _)| *t)
                                .unwrap_or_default();
                            sounds_data.push(crate::common::core::vrtx::VrtxSound {
                                name: name.to_string(),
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
                        }
                    }
                    let gravity_val = if let Some(g) = ui_res.gravity.as_ref() {
                        g.0
                    } else {
                        Vec3::new(0.0, -186.9 * 0.28, 0.0)
                    };
                    let cam_transform =
                        if let Some(cam_t) = queries.camera_transform_query.iter().next() {
                            *cam_t
                        } else {
                            Transform::IDENTITY
                        };
                    let players = if let Some(ps) = ui_res.players_service.as_ref() {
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
                        gravity: gravity_val,
                        settings: crate::common::core::vrtx::VrtxSettings {
                            ssao: ui_state.graphics_settings.ssao,
                            bloom: ui_state.graphics_settings.bloom,
                            show_studs: ui_res.workspace_studs.enabled,
                            disable_all_bevels: ui_res.workspace_bevels.0,
                        },
                        lighting: crate::common::core::vrtx::VrtxLighting::from(
                            &*ui_res.lighting_config,
                        ),
                        players,
                        camera_transform: cam_transform,
                        tools: tool_objects::snapshot(queries, &ui_res.brick_colors),
                        bricks: bricks_data,
                        scripts: scripts_data,
                        images: images_data,
                        meshes: meshes_data,
                        textures: textures_data,
                        sounds: sounds_data,
                    };
                    state.to_bytes().map_err(|e| e.to_string())
                })();
                match build_result {
                    Ok(bytes) => {
                        crate::studio::publish::start_publish(
                            &mut *ui_state.publish_window,
                            publish_ukey,
                            req.title,
                            req.description,
                            bytes,
                        );
                    }
                    Err(e) => {
                        ui_state.publish_window.publishing = false;
                        ui_state.publish_window.status = Some(e);
                    }
                }
            }
        }
    }
}
