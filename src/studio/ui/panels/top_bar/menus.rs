use crate::common::game::bricks::BRICK_METALLIC;
use crate::common::game::bricks::BRICK_PERCEPTUAL_ROUGHNESS;
use crate::common::game::bricks::BRICK_REFLECTANCE;
use crate::common::game::bricks::data::spawn_brick;
use crate::studio::tools::StudioEditAction;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;

use super::super::context_menu::ScriptKind;
use super::insert_decal;
use crate::studio::auth::StoredCredentials;
use crate::studio::ui::{
    UiQueries, UiResources, UiStateResources, assets::StudioTextures, layout::StudioLayout,
};

pub(super) fn file(
    ui: &mut egui::Ui,
    res: &mut UiResources,
    state: &mut UiStateResources,
    queries: &mut UiQueries,
    auth_creds: Option<&StoredCredentials>,
) {
    let is_logged_in = auth_creds.is_some();
    let materials = &mut res.materials;
    let studs_materials = &mut res.studs_materials;
    let lighting_config = &mut res.lighting_config;
    let gravity = &mut res.gravity;
    let players_service = &mut res.players_service;
    let workspace_studs = &mut res.workspace_studs;
    let explorer_query = &queries.explorer_query;
    let studs_query = &queries.studs_query;
    let brick_materials = &queries.brick_materials;
    let images_query = &queries.image_entities_query;
    let spawn_locations = &queries.spawn_locations;
    let entities_query = &mut queries.entities_query;
    let camera_transform_query = &mut queries.camera_transform_query;
    let graphics_settings = &mut state.graphics_settings;
    let onboarding_data = &mut state.onboarding_data;
    let publish_window = &mut state.publish_window;
    let file_dialog_state = &state.file_dialog_state;

    let save_enabled = !onboarding_data.save_path.is_empty();
    if ui
        .add_enabled(save_enabled, egui::Button::new("Save"))
        .clicked()
    {
        let mut bricks_data = Vec::new();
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
        ) in entities_query.iter()
        {
            if brick_opt.is_some() {
                let shape = shape_opt
                    .as_ref()
                    .map(|s| s.shape)
                    .unwrap_or(crate::common::game::bricks::components::BrickShape::Block);
                let mut current_color = Color::Srgba(Srgba::new(0.84, 0.24, 0.16, 1.0));
                if let Some(studs_mat_handle) = studs_mat_opt {
                    if let Some(mat) = studs_materials.get(&studs_mat_handle.0) {
                        current_color = mat.base.base_color;
                    }
                } else if let Some(mat_handle) = mat_opt {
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
                let spawn_location = spawn_locations.get(entity).ok().copied();
                bricks_data.push(crate::common::core::vrtx::VrtxBrick {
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
                    show_studs: studs_query.get(entity).map(|s| s.enabled).unwrap_or(true),
                    material: brick_materials.get(entity).copied().unwrap_or(
                        crate::common::game::bricks::components::BrickMaterial::SmoothPlastic,
                    ),
                });
            }
        }

        let mut scripts_data = Vec::new();
        for (_entity, name, child_of_opt, _, _, s_opt, l_opt, m_opt, _, _, _, _) in
            explorer_query.iter()
        {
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
        for (_entity, name, child_of_opt, image_opt) in images_query.iter() {
            if let Some(image) = image_opt {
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
                images_data.push(crate::common::core::vrtx::VrtxImage {
                    name: name.to_string(),
                    asset_id: image.asset_id,
                    face: image.face.as_ref().map(|f| f.as_str().to_string()),
                    parent_name,
                    transform,
                });
            }
        }

        let mut meshes_data = Vec::new();
        for (_entity, name, child_of_opt, _, _, _, _, _, _, _, mesh_opt, _) in explorer_query.iter()
        {
            if let Some(mesh) = mesh_opt {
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
                meshes_data.push(crate::common::core::vrtx::VrtxMesh {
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
            explorer_query.iter()
        {
            if let Some(texture) = texture_opt {
                let mut parent_name = None;
                if let Some(child_of) = child_of_opt {
                    if let Ok((_, p_name, _, _, _, _, _, _, _, _, _, _)) =
                        explorer_query.get(child_of.parent())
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
            explorer_query.iter()
        {
            if let Some(sound) = sound_opt {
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

        let gravity_val = if let Some(g) = gravity.as_ref() {
            g.0
        } else {
            Vec3::new(0.0, -186.9 * 0.28, 0.0)
        };
        let cam_transform = if let Some(cam_t) = camera_transform_query.iter().next() {
            *cam_t
        } else {
            Transform::IDENTITY
        };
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
            gravity: gravity_val,
            settings: crate::common::core::vrtx::VrtxSettings {
                ssao: graphics_settings.ssao,
                contact_shadows: graphics_settings.contact_shadows,
                bloom: graphics_settings.bloom,
                show_studs: workspace_studs.enabled,
            },
            lighting: crate::common::core::vrtx::VrtxLighting::from(&**lighting_config),
            players,
            camera_transform: cam_transform,
            bricks: bricks_data,
            scripts: scripts_data,
            images: images_data,
            meshes: meshes_data,
            textures: textures_data,
            sounds: sounds_data,
        };
        let _ = state.save_to_file(&onboarding_data.save_path);
        ui.close();
    }

    let is_open = file_dialog_state
        .is_open
        .load(std::sync::atomic::Ordering::Relaxed);
    if ui
        .add_enabled(!is_open, egui::Button::new("Save As..."))
        .clicked()
    {
        file_dialog_state
            .is_open
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let tx = file_dialog_state.tx.clone();
        std::thread::spawn(move || {
            if let Some(path) = crate::studio::ui::resources::save_file_dialog("Rave Project") {
                let _ = tx.send(crate::studio::ui::resources::FileDialogResult::SaveAs(path));
            } else {
                let _ = tx.send(crate::studio::ui::resources::FileDialogResult::Cancel);
            }
        });
        ui.close();
    }
    if ui
        .add_enabled(!is_open, egui::Button::new("Open..."))
        .clicked()
    {
        file_dialog_state
            .is_open
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let tx = file_dialog_state.tx.clone();
        std::thread::spawn(move || {
            if let Some(path) = crate::studio::ui::resources::pick_file_dialog("Rave Project") {
                let _ = tx.send(crate::studio::ui::resources::FileDialogResult::OpenFile(
                    path,
                ));
            } else {
                let _ = tx.send(crate::studio::ui::resources::FileDialogResult::Cancel);
            }
        });
        ui.close();
    }
    ui.separator();
    let publish_res = ui
        .add_enabled(is_logged_in, egui::Button::new("Publish to VERTEXIA"))
        .on_disabled_hover_text(crate::studio::auth::LOGIN_REQUIRED_TOOLTIP);
    if publish_res.clicked() {
        if is_logged_in {
            if publish_window.title.trim().is_empty() && !onboarding_data.name.trim().is_empty() {
                publish_window.title = onboarding_data.name.clone();
            }
            publish_window.open = true;
            publish_window.status = None;
            if publish_window.editing_game_id.is_none() {
                publish_window.show_create_form = false;
            }
            ui.close();
        }
    }
}

pub(super) fn edit(ui: &mut egui::Ui, res: &mut UiResources, state: &mut UiStateResources) {
    let action_writer = &mut res.action_writer;
    let edit_actions = &mut res.edit_actions;
    let history = &mut res.history;
    let copied_buffer = &mut state.copiedbuffer;
    let selection = &mut *state.selection;

    let can_undo = !history.undo_stack.is_empty();
    if ui
        .add_enabled(can_undo, egui::Button::new("Undo  Ctrl+Z"))
        .clicked()
    {
        action_writer.write(crate::studio::tools::UndoRedoAction::Undo);
        ui.close();
    }
    let can_redo = !history.redo_stack.is_empty();
    if ui
        .add_enabled(can_redo, egui::Button::new("Redo  Ctrl+Y"))
        .clicked()
    {
        action_writer.write(crate::studio::tools::UndoRedoAction::Redo);
        ui.close();
    }
    ui.separator();
    let has_selection = !selection.entities.is_empty();
    let can_paste = copied_buffer.0.is_some();
    for (enabled, label, action) in [
        (
            selection.entities.len() == 1,
            "Cut  Ctrl+X",
            StudioEditAction::Cut,
        ),
        (has_selection, "Copy  Ctrl+C", StudioEditAction::Copy),
        (can_paste, "Paste  Ctrl+V", StudioEditAction::Paste),
        (
            has_selection,
            "Duplicate  Ctrl+D",
            StudioEditAction::Duplicate,
        ),
        (has_selection, "Delete  Del", StudioEditAction::Delete),
    ] {
        if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
            edit_actions.write(action);
            ui.close();
        }
    }
    ui.separator();
    if ui.button("Select All  Ctrl+A").clicked() {
        edit_actions.write(StudioEditAction::SelectAll);
        ui.close();
    }
    if ui
        .add_enabled(has_selection, egui::Button::new("Clear Selection"))
        .clicked()
    {
        selection.entities.clear();
        selection.entity = None;
        selection.workspace_selected = false;
        selection.players_selected = false;
        selection.lighting_selected = false;
        ui.close();
    }
}

pub(super) fn insert(
    ui: &mut egui::Ui,
    res: &mut UiResources,
    state: &mut UiStateResources,
    queries: &mut UiQueries,
    icons: &StudioTextures,
    auth_creds: Option<&StoredCredentials>,
) {
    let camera_transform = queries.camera_transform_query.iter().next().map(|t| *t);
    let is_logged_in = auth_creds.is_some();
    let commands = &mut res.commands;
    let meshes = &mut res.meshes;
    let studs_materials = &mut res.studs_materials;
    let count = &mut res.count;
    let snap_config = &mut res.snap_config;
    let history = &mut res.history;
    let workspace_studs = &mut res.workspace_studs;
    let studs_assets = &res.studs_assets;
    let entities_query = &mut queries.entities_query;
    let selection = &mut *state.selection;
    let image_tex = icons.image_tex;
    let mesh_tex = icons.mesh_tex;
    let sound_tex = icons.sound_tex;
    let brick_tex = icons.brick_tex;
    let script_tex = icons.script_tex;
    let localscript_tex = icons.localscript_tex;
    let modulescript_tex = icons.modulescript_tex;
    let decal_parent = selection.entity.filter(|&entity| {
        entities_query
            .get(entity)
            .is_ok_and(|(_, _, _, _, _, brick, shape, ..)| {
                brick.is_some()
                    && shape.is_some_and(|shape| {
                        shape.shape == crate::common::game::bricks::components::BrickShape::Block
                    })
            })
    });

    ui.set_min_width(160.0);
    if ui
        .add(egui::Button::image_and_text(
            (brick_tex, egui::vec2(16.0, 16.0)),
            "Block",
        ))
        .clicked()
    {
        let shape = crate::common::game::bricks::components::BrickShape::Block;
        let mut spawn_pos = Vec3::new(0.0, 0.14, 0.0);
        if let Some(cam_t) = camera_transform.as_ref() {
            let camera_pos = cam_t.translation;
            let camera_forward = cam_t.forward();
            let mut found_hit = false;
            if camera_forward.y.abs() > 0.001 {
                let resting_y = 0.5 * 0.28;
                let t = (resting_y - camera_pos.y) / camera_forward.y;
                if t > 0.0 && t < 100.0 {
                    let hit_pos = camera_pos + camera_forward * t;
                    if hit_pos.x.abs() <= 25.0 && hit_pos.z.abs() <= 25.0 {
                        spawn_pos = hit_pos;
                        found_hit = true;
                    }
                }
            }
            if !found_hit {
                spawn_pos = camera_pos + camera_forward * (10.0 * 0.28);
            }
        }
        if snap_config.enabled && snap_config.distance > 0.0 {
            let snap_interval = snap_config.distance * 0.28;
            let half_ext = Vec3::new(2.0 * 0.28, 0.5 * 0.28, 1.0 * 0.28);
            spawn_pos.x =
                ((spawn_pos.x - half_ext.x) / snap_interval).round() * snap_interval + half_ext.x;
            spawn_pos.z =
                ((spawn_pos.z - half_ext.z) / snap_interval).round() * snap_interval + half_ext.x;
            spawn_pos.y =
                ((spawn_pos.y - half_ext.y) / snap_interval).round() * snap_interval + half_ext.y;
            if spawn_pos.y < half_ext.y {
                spawn_pos.y = half_ext.y;
            }
        }
        let new_entity = spawn_brick(
            commands,
            meshes,
            studs_materials,
            studs_assets,
            count,
            spawn_pos,
            shape,
        );
        commands
            .entity(new_entity)
            .insert(crate::common::game::bricks::components::BrickStuds {
                enabled: workspace_studs.enabled,
            });
        let default_name = format!("Part{}", count.count - 1);
        let default_mesh = Some(Mesh3d(
            meshes.add(crate::common::game::bricks::block_brick_mesh(Vec3::ONE)),
        ));
        let data = crate::common::game::bricks::data::BrickData {
            global_transform: None,
            spawn_location: None,
            texture: None,
            image: None,
            visual_children: Vec::new(),
            transform: Transform::from_translation(spawn_pos),
            name: default_name,
            is_brick: true,
            shape,
            mesh: default_mesh,
            mesh_asset: None,
            sound_asset: None,
            standard_material: None,
            studs_material: Some(MeshMaterial3d(studs_materials.add(ExtendedMaterial {
                base: StandardMaterial {
                    base_color: Color::srgb(0.84, 0.24, 0.16),
                    perceptual_roughness: BRICK_PERCEPTUAL_ROUGHNESS,
                    reflectance: BRICK_REFLECTANCE,
                    metallic: BRICK_METALLIC,
                    ..default()
                },
                extension: crate::common::game::bricks::studs::StudsExtension::from_assets(
                    studs_assets,
                    crate::common::game::bricks::studs_style_for_shape(shape),
                ),
            }))),
            parent: None,
            physics: Some(crate::common::game::bricks::components::BrickPhysics::default()),
            studs: workspace_studs.enabled,
            color: None,
            material: crate::common::game::bricks::components::BrickMaterial::SmoothPlastic,
        };
        history.push_command(crate::studio::tools::UndoCommand::Spawn {
            entity: new_entity,
            data,
        });
        ui.close();
    }
    if ui
        .add(egui::Button::image_and_text(
            (brick_tex, egui::vec2(16.0, 16.0)),
            "Sphere",
        ))
        .clicked()
    {
        let shape = crate::common::game::bricks::components::BrickShape::Sphere;
        let mut spawn_pos = Vec3::new(0.0, 0.14, 0.0);
        if let Some(cam_t) = camera_transform.as_ref() {
            let camera_pos = cam_t.translation;
            let camera_forward = cam_t.forward();
            let mut found_hit = false;
            if camera_forward.y.abs() > 0.001 {
                let resting_y = 0.5 * 0.28;
                let t = (resting_y - camera_pos.y) / camera_forward.y;
                if t > 0.0 && t < 100.0 {
                    let hit_pos = camera_pos + camera_forward * t;
                    if hit_pos.x.abs() <= 25.0 && hit_pos.z.abs() <= 25.0 {
                        spawn_pos = hit_pos;
                        found_hit = true;
                    }
                }
            }
            if !found_hit {
                spawn_pos = camera_pos + camera_forward * (10.0 * 0.28);
            }
        }
        if snap_config.enabled && snap_config.distance > 0.0 {
            let snap_interval = snap_config.distance * 0.28;
            let half_ext = Vec3::new(1.0 * 0.28, 1.0 * 0.28, 1.0 * 0.28);
            spawn_pos.x =
                ((spawn_pos.x - half_ext.x) / snap_interval).round() * snap_interval + half_ext.x;
            spawn_pos.z =
                ((spawn_pos.z - half_ext.z) / snap_interval).round() * snap_interval + half_ext.x;
            spawn_pos.y =
                ((spawn_pos.y - half_ext.y) / snap_interval).round() * snap_interval + half_ext.y;
            if spawn_pos.y < half_ext.y {
                spawn_pos.y = half_ext.y;
            }
        }
        let new_entity = spawn_brick(
            commands,
            meshes,
            studs_materials,
            studs_assets,
            count,
            spawn_pos,
            shape,
        );
        commands
            .entity(new_entity)
            .insert(crate::common::game::bricks::components::BrickStuds {
                enabled: workspace_studs.enabled,
            });
        let default_name = format!("Sphere{}", count.count - 1);
        let default_mesh = Some(Mesh3d(meshes.add(Sphere::new(1.0 * 0.28))));
        let data = crate::common::game::bricks::data::BrickData {
            global_transform: None,
            spawn_location: None,
            texture: None,
            image: None,
            visual_children: Vec::new(),
            transform: Transform::from_translation(spawn_pos),
            name: default_name,
            is_brick: true,
            shape,
            mesh: default_mesh,
            mesh_asset: None,
            sound_asset: None,
            standard_material: None,
            studs_material: Some(MeshMaterial3d(studs_materials.add(ExtendedMaterial {
                base: StandardMaterial {
                    base_color: Color::srgb(0.84, 0.24, 0.16),
                    perceptual_roughness: BRICK_PERCEPTUAL_ROUGHNESS,
                    reflectance: BRICK_REFLECTANCE,
                    metallic: BRICK_METALLIC,
                    ..default()
                },
                extension: crate::common::game::bricks::studs::StudsExtension::from_assets(
                    studs_assets,
                    crate::common::game::bricks::studs_style_for_shape(shape),
                ),
            }))),
            parent: None,
            physics: Some(crate::common::game::bricks::components::BrickPhysics::default()),
            studs: workspace_studs.enabled,
            color: None,
            material: crate::common::game::bricks::components::BrickMaterial::SmoothPlastic,
        };
        history.push_command(crate::studio::tools::UndoCommand::Spawn {
            entity: new_entity,
            data,
        });
        ui.close();
    }
    ui.separator();
    for (kind, icon) in ScriptKind::ALL
        .into_iter()
        .zip([script_tex, localscript_tex, modulescript_tex])
    {
        if ui
            .add(egui::Button::image_and_text(
                (icon, egui::vec2(16.0, 16.0)),
                kind.label(),
            ))
            .clicked()
        {
            kind.spawn(commands, selection.entity);
            ui.close();
        }
    }
    ui.separator();
    let image_insert_res = ui
        .add_enabled(
            is_logged_in,
            egui::Button::image_and_text((image_tex, egui::vec2(16.0, 16.0)), "Image"),
        )
        .on_disabled_hover_text(crate::studio::auth::LOGIN_REQUIRED_TOOLTIP);
    if image_insert_res.clicked() {
        let mut spawn_pos = Vec3::new(0.0, 0.001, 0.0);
        let mut spawn_rotation = Quat::IDENTITY;
        if let Some(cam_t) = camera_transform.as_ref() {
            let camera_pos = cam_t.translation;
            let camera_forward = cam_t.forward();
            let mut found_hit = false;
            if camera_forward.y.abs() > 0.001 {
                let resting_y = 0.001;
                let t = (resting_y - camera_pos.y) / camera_forward.y;
                if t > 0.0 && t < 100.0 {
                    let hit_pos = camera_pos + camera_forward * t;
                    if hit_pos.x.abs() <= 25.0 && hit_pos.z.abs() <= 25.0 {
                        spawn_pos = hit_pos;
                        found_hit = true;
                    }
                }
            }
            if !found_hit {
                spawn_pos = camera_pos + camera_forward * (10.0 * 0.28);
            }
            let yaw = f32::atan2(camera_forward.x, camera_forward.z);
            spawn_rotation = Quat::from_rotation_y(yaw);
        }
        commands.spawn((
            Transform::from_translation(spawn_pos)
                .with_rotation(spawn_rotation)
                .with_scale(Vec3::new(2.0 * 0.28, 2.0 * 0.28, 0.001)),
            Name::new("Image"),
            crate::common::game::assets::components::Image {
                asset_id: 0,
                face: None,
            },
            Pickable::default(),
            Visibility::Visible,
        ));
        ui.close();
    }
    if insert_decal(
        ui,
        image_tex,
        decal_parent,
        is_logged_in,
        commands,
        history,
        selection,
    ) {
        ui.close();
    }
    let mesh_insert_res = ui
        .add_enabled(
            is_logged_in,
            egui::Button::image_and_text((mesh_tex, egui::vec2(16.0, 16.0)), "Mesh"),
        )
        .on_disabled_hover_text(crate::studio::auth::LOGIN_REQUIRED_TOOLTIP);
    if mesh_insert_res.clicked() {
        let mut spawn_pos = Vec3::new(0.0, 0.001, 0.0);
        let mut spawn_rotation = Quat::IDENTITY;
        if let Some(cam_t) = camera_transform.as_ref() {
            let camera_pos = cam_t.translation;
            let camera_forward = cam_t.forward();
            let mut found_hit = false;
            if camera_forward.y.abs() > 0.001 {
                let resting_y = 0.001;
                let t = (resting_y - camera_pos.y) / camera_forward.y;
                if t > 0.0 && t < 100.0 {
                    let hit_pos = camera_pos + camera_forward * t;
                    if hit_pos.x.abs() <= 25.0 && hit_pos.z.abs() <= 25.0 {
                        spawn_pos = hit_pos;
                        found_hit = true;
                    }
                }
            }
            if !found_hit {
                spawn_pos = camera_pos + camera_forward * (10.0 * 0.28);
            }
            let yaw = f32::atan2(camera_forward.x, camera_forward.z);
            spawn_rotation = Quat::from_rotation_y(yaw);
        }
        let cmd = commands.spawn((
            Transform::from_translation(spawn_pos)
                .with_rotation(spawn_rotation)
                .with_scale(Vec3::ONE),
            Name::new("Mesh"),
            crate::common::game::assets::components::Mesh {
                asset_id: 0,
                normalize: false,
            },
            crate::common::game::bricks::components::BrickPhysics::default(),
            avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
            Pickable::default(),
            Visibility::Visible,
        ));
        let new_entity = cmd.id();
        if let Some(parent) = selection.entity {
            commands.entity(parent).add_child(new_entity);
        }
        ui.close();
    }
    let sound_insert_res = ui
        .add_enabled(
            is_logged_in,
            egui::Button::image_and_text((sound_tex, egui::vec2(16.0, 16.0)), "Sound"),
        )
        .on_disabled_hover_text(crate::studio::auth::LOGIN_REQUIRED_TOOLTIP);
    if sound_insert_res.clicked() {
        let mut spawn_pos = Vec3::new(0.0, 0.001, 0.0);
        let mut spawn_rotation = Quat::IDENTITY;
        if let Some(cam_t) = camera_transform.as_ref() {
            let camera_pos = cam_t.translation;
            let camera_forward = cam_t.forward();
            let mut found_hit = false;
            if camera_forward.y.abs() > 0.001 {
                let resting_y = 0.001;
                let t = (resting_y - camera_pos.y) / camera_forward.y;
                if t > 0.0 && t < 100.0 {
                    let hit_pos = camera_pos + camera_forward * t;
                    if hit_pos.x.abs() <= 25.0 && hit_pos.z.abs() <= 25.0 {
                        spawn_pos = hit_pos;
                        found_hit = true;
                    }
                }
            }
            if !found_hit {
                spawn_pos = camera_pos + camera_forward * (10.0 * 0.28);
            }
            let yaw = f32::atan2(camera_forward.x, camera_forward.z);
            spawn_rotation = Quat::from_rotation_y(yaw);
        }
        let cmd = commands.spawn((
            Transform::from_translation(spawn_pos)
                .with_rotation(spawn_rotation)
                .with_scale(Vec3::ONE),
            Name::new("Sound"),
            crate::common::game::assets::components::Sound::default(),
            Pickable::default(),
            Visibility::Visible,
        ));
        let new_entity = cmd.id();
        if let Some(parent) = selection.entity {
            commands.entity(parent).add_child(new_entity);
        }
        ui.close();
    }
}

pub(super) fn view(
    ui: &mut egui::Ui,
    res: &mut UiResources,
    state: &mut UiStateResources,
    queries: &mut UiQueries,
    layout: &mut StudioLayout,
) {
    let edit_actions = &mut res.edit_actions;
    let workspace_studs = &mut res.workspace_studs;
    let show_audio = &mut res.show_audio;
    let camera_transform_query = &mut queries.camera_transform_query;
    let selection = &mut *state.selection;

    let mut show_studs = workspace_studs.enabled;
    if ui.checkbox(&mut show_studs, "Show Studs").changed() {
        workspace_studs.enabled = show_studs;
    }
    let mut show_audio_enabled = show_audio.enabled;
    if ui.checkbox(&mut show_audio_enabled, "Show Audio").changed() {
        show_audio.enabled = show_audio_enabled;
    }
    ui.separator();
    if ui.button("Focus on Selection  (F)").clicked() {
        edit_actions.write(StudioEditAction::FocusSelection);
        ui.close();
    }
    if ui.button("Reset Camera").clicked() {
        if let Some(mut cam_t) = camera_transform_query.iter_mut().next() {
            *cam_t = Transform::from_xyz(0.0, 12.0, 14.0).looking_at(Vec3::ZERO, Vec3::Y);
        }
        ui.close();
    }
    ui.separator();
    if ui.button("Select Workspace").clicked() {
        selection.entity = None;
        selection.entities.clear();
        selection.workspace_selected = true;
        selection.players_selected = false;
        selection.lighting_selected = false;
        ui.close();
    }
    if ui.button("Select Players").clicked() {
        selection.entity = None;
        selection.entities.clear();
        selection.workspace_selected = false;
        selection.players_selected = true;
        selection.lighting_selected = false;
        ui.close();
    }
    if ui.button("Select Lighting").clicked() {
        selection.entity = None;
        selection.entities.clear();
        selection.workspace_selected = false;
        selection.players_selected = false;
        selection.lighting_selected = true;
        ui.close();
    }
    ui.separator();
    layout.view_menu(ui);
}

pub(super) fn test(
    ui: &mut egui::Ui,
    res: &mut UiResources,
    state: &mut UiStateResources,
    queries: &mut UiQueries,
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
    let playtest_client_query = &queries.playtest_client_query;
    let studs_query = &queries.studs_query;
    let brick_materials = &queries.brick_materials;
    let mesh_assets = &queries.mesh_asset_query;
    let images_query = &queries.image_entities_query;
    let replicated_images = &queries.replicated_images_query;
    let texture_assets = &queries.texture_asset_query;
    let sound_assets = &queries.sound_asset_query;
    let spawn_locations = &queries.spawn_locations;
    let entities_query = &mut queries.entities_query;
    let graphics_settings = &mut state.graphics_settings;
    let playtest_state = &mut state.playtest_state;
    let playtest_backup = &mut state.playtest_backup;
    let selection = &mut *state.selection;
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
    if ui
        .add_enabled(!is_playing, egui::Button::new("Play  ▶"))
        .clicked()
    {
        physics_action_writer.write(crate::common::game::physics::PhysicsSimulationAction::Play);
        ui.close();
    }
    if ui
        .add_enabled(is_playing, egui::Button::new("Stop  ■"))
        .clicked()
    {
        physics_action_writer.write(crate::common::game::physics::PhysicsSimulationAction::Stop);
        ui.close();
    }
    ui.separator();
    let playtesting_active = playtest_state.active;
    if ui
        .add_enabled(!playtesting_active, egui::Button::new("Play In Studio"))
        .clicked()
    {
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
        let mut backup_bricks = Vec::new();
        for (entity, _, _name, _, _, brick_opt, _, _, _, _, _, _) in entities_query.iter() {
            if brick_opt.is_some() {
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
                ) {
                    if let Ok(backup) = physics_backups.get(entity) {
                        data.transform = backup.0;
                    }
                    backup_bricks.push(data);
                }
                commands.entity(entity).try_despawn();
            }
        }
        playtest_backup.bricks = backup_bricks;
        let mut backup_scripts = Vec::new();
        for (_entity, _name, child_of_opt, _, _, s_opt, l_opt, m_opt, _, _, _, _) in
            explorer_query.iter()
        {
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
        let mut backup_images = Vec::new();
        for (_entity, _name, child_of_opt, image_opt) in images_query.iter() {
            if let Some(image) = image_opt {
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
            if let Some(mesh) = mesh_opt {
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
            if let Some(texture) = texture_opt {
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
            if let Some(sound) = sound_opt {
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
                contact_shadows: graphics_settings.contact_shadows,
                bloom: graphics_settings.bloom,
                show_studs: workspace_studs.enabled,
            },
            lighting: crate::common::core::vrtx::VrtxLighting::from(&**lighting_config),
            players,
            camera_transform: Transform::IDENTITY,
            bricks: playtest_backup
                .bricks
                .iter()
                .map(|b| {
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
                        spawn_location: b.spawn_location,
                        name: b.name.clone(),
                        transform: b.export_transform(),
                        shape: b.shape,
                        color: current_color,
                        physics_enabled,
                        bounciness,
                        player_can_collide,
                        friction,
                        gravity_scale,
                        mass,
                        show_studs: b.studs,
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
                    lightyear::prelude::client::NetcodeClient::new(auth, netcode_config).unwrap(),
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
        ui.close();
    }
    if ui
        .add_enabled(playtesting_active, egui::Button::new("Stop Playtest"))
        .clicked()
    {
        playtest_state.active = false;
        selection.entity = None;
        selection.entities.clear();
        selection.workspace_selected = false;
        selection.players_selected = false;
        selection.lighting_selected = false;
        crate::scripting::output::end_run();
        crate::app::server::bootstrap::request_playtest_server_shutdown();
        if let Some(client_entity) = playtest_client_query.iter().next() {
            commands.trigger(lightyear::prelude::client::Disconnect {
                entity: client_entity,
            });
            commands.entity(client_entity).try_despawn();
        }
        for (entity, _, _name, _, _, brick_opt, _, _, _, _, _, _) in entities_query.iter() {
            let name_str = _name.as_str();
            if brick_opt.is_some() || name_str == "Player" || name_str.starts_with("Player_") {
                commands.entity(entity).try_despawn();
            }
        }
        for entity in replicated_images {
            commands.entity(entity).try_despawn();
        }
        for (entity, _, _, _, _, _, _, _, _, _, mesh_opt, sound_opt) in explorer_query.iter() {
            if mesh_opt.is_some() || sound_opt.is_some() {
                commands.entity(entity).try_despawn();
            }
        }
        let mut named_entities = std::collections::HashMap::new();
        for brick_data in playtest_backup.bricks.drain(..) {
            let name = brick_data.name.clone();
            let new_entity =
                crate::common::game::bricks::data::spawn_from_data(commands, &brick_data);
            named_entities.insert(name, new_entity);
        }
        playtest_backup.restore_meshes(commands, &mut named_entities);
        for image_data in playtest_backup.images.drain(..) {
            let face = image_data
                .face
                .as_deref()
                .and_then(crate::common::game::assets::components::ImageFace::from_str);
            let cmd = commands.spawn((
                image_data.transform,
                Name::new(image_data.name),
                crate::common::game::assets::components::Image {
                    asset_id: image_data.asset_id,
                    face,
                },
                Pickable::default(),
                Visibility::Visible,
            ));
            let new_image_entity = cmd.id();
            if let Some(ref p_name) = image_data.parent_name {
                if let Some(&parent_entity) = named_entities.get(p_name) {
                    commands.entity(parent_entity).add_child(new_image_entity);
                }
            }
        }
        for script_data in playtest_backup.scripts.drain(..) {
            let mut cmd = commands.spawn(Name::new(script_data.name));
            match script_data.script_type {
                0 => {
                    cmd.insert(crate::scripting::ecs::ServerScript {
                        code: script_data.code,
                        enabled: script_data.enabled,
                        started: false,
                        running_code: String::new(),
                    });
                }
                1 => {
                    cmd.insert((
                        crate::scripting::ecs::LocalScript {
                            code: script_data.code,
                            enabled: script_data.enabled,
                            started: false,
                            running_code: String::new(),
                        },
                        lightyear::prelude::Replicate::default(),
                    ));
                }
                _ => {
                    cmd.insert((
                        crate::scripting::ecs::ModuleScript {
                            code: script_data.code,
                        },
                        lightyear::prelude::Replicate::default(),
                    ));
                }
            }
            let new_script_entity = cmd.id();
            if let Some(ref p_name) = script_data.parent_name {
                if let Some(&parent_entity) = named_entities.get(p_name) {
                    commands.entity(parent_entity).add_child(new_script_entity);
                }
            }
        }
        for sound_data in playtest_backup.sounds.drain(..) {
            let cmd = commands.spawn((
                sound_data.transform,
                Name::new(sound_data.name.clone()),
                crate::common::game::assets::components::Sound {
                    asset_id: sound_data.asset_id,
                    volume: crate::common::game::assets::components::Sound::clamp_volume(
                        sound_data.volume,
                    ),
                    speed: crate::common::game::assets::components::Sound::clamp_speed(
                        sound_data.speed,
                    ),
                    looped: sound_data.looped,
                    replicate_time: sound_data.replicate_time,
                    playing: sound_data.playing,
                    spatial: sound_data.spatial,
                    position: 0.0,
                },
                Pickable::default(),
                Visibility::Visible,
            ));
            let new_sound_entity = cmd.id();
            named_entities.insert(sound_data.name, new_sound_entity);
            if let Some(ref p_name) = sound_data.parent_name {
                if let Some(&parent_entity) = named_entities.get(p_name) {
                    commands.entity(parent_entity).add_child(new_sound_entity);
                }
            }
        }
        for (entity, _, _, _, _, _, _, _, _, _, _, _) in entities_query.iter() {
            commands.entity(entity).try_remove::<(
                avian3d::prelude::RigidBody,
                avian3d::prelude::Collider,
                crate::common::game::physics::TransformBackup,
                crate::common::game::physics::PhysicsAttached,
                avian3d::prelude::Friction,
                avian3d::prelude::Restitution,
                avian3d::prelude::GravityScale,
                avian3d::prelude::Mass,
                avian3d::prelude::LinearDamping,
                avian3d::prelude::AngularDamping,
                avian3d::prelude::SleepThreshold,
            )>();
        }
        if let Some(gravity_val) = playtest_backup.gravity.take() {
            if let Some(g) = gravity {
                g.0 = gravity_val;
            }
        }
        if let Some(ps_val) = playtest_backup.players_service.take() {
            if let Some(ps) = players_service {
                **ps = ps_val.clone();
            }
            if let Ok(mut shared) = crate::studio::tools::SHARED_PLAYERS_SERVICE.write() {
                *shared = ps_val;
            }
        }
        ui.close();
    }
    ui.separator();
    if ui.button("Clear Output").clicked() {
        crate::scripting::output::clear_entries();
        ui.close();
    }
}
