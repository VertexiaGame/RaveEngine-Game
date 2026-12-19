use super::{UiQueries, UiResources, UiStateResources, components, visuals as theme};
use bevy::prelude::*;
use bevy_egui::egui;

pub(super) fn draw_stop_overlay(
    ctx: &egui::Context,
    ui_res: &mut UiResources,
    ui_state: &mut UiStateResources,
    queries: &mut UiQueries,
) {
    egui::Area::new(egui::Id::new("stop_playtest_overlay"))
        .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 10.0))
        .show(ctx, |ui| {
            components::raised_frame(ui.style())
                .inner_margin(egui::Margin::same(6))
                .show(ui, |ui| {
                    if components::action(ui, "Stop playtest", true, theme::ERROR).clicked() {
                        stop_playtest(ui_res, ui_state, queries);
                    }
                });
        });
}

fn stop_playtest(
    ui_res: &mut UiResources,
    ui_state: &mut UiStateResources,
    queries: &mut UiQueries,
) {
    ui_state.playtest_state.active = false;

    crate::app::server::bootstrap::request_playtest_server_shutdown();

    for e in queries.playtest_client_query.iter() {
        ui_res
            .commands
            .trigger(lightyear::prelude::client::Disconnect { entity: e });
        ui_res.commands.entity(e).try_despawn();
    }

    for (entity, _, name, _, _, brick_opt, _, _, _, _, _, _) in queries.entities_query.iter() {
        let name_str = name.as_str();
        if brick_opt.is_some() || name_str == "Player" || name_str.starts_with("Player_") {
            ui_res.commands.entity(entity).try_despawn();
        }
    }

    for camera_entity in queries.playtest_cameras.iter() {
        ui_res.commands.entity(camera_entity).try_despawn();
    }

    for visual_entity in queries.playtest_visuals.iter() {
        ui_res.commands.entity(visual_entity).try_despawn();
    }

    for player_entity in queries.playtest_players.iter() {
        ui_res.commands.entity(player_entity).try_despawn();
    }

    for (entity, _, name, child_of_opt, _, brick_opt, _, _, _, _, _, _) in
        queries.entities_query.iter()
    {
        if child_of_opt.is_none() && brick_opt.is_none() {
            let n = name.as_str();
            if n == "LocalPlayer" || n.starts_with("Player_") {
                ui_res.commands.entity(entity).try_despawn();
            }
        }
    }

    for (entity, _, _, _, _, s_opt, l_opt, m_opt, _, _, _, _) in queries.explorer_query.iter() {
        if s_opt.is_some() || l_opt.is_some() || m_opt.is_some() {
            ui_res.commands.entity(entity).try_despawn();
        }
    }

    for (entity, _, _, _) in queries.image_entities_query.iter() {
        ui_res.commands.entity(entity).try_despawn();
    }

    for (entity, _, _, _, _, _, _, _, _, _, mesh_opt, sound_opt) in queries.explorer_query.iter() {
        if mesh_opt.is_some() || sound_opt.is_some() {
            ui_res.commands.entity(entity).try_despawn();
        }
    }

    let mut named_entities = std::collections::HashMap::new();
    for brick_data in ui_state.playtest_backup.bricks.drain(..) {
        let name = brick_data.name.clone();
        let new_entity =
            crate::common::game::bricks::data::spawn_from_data(&mut ui_res.commands, &brick_data);
        named_entities.insert(name, new_entity);
    }

    ui_state
        .playtest_backup
        .restore_meshes(&mut ui_res.commands, &mut named_entities);
    for image_data in ui_state.playtest_backup.images.drain(..) {
        let face = image_data
            .face
            .as_deref()
            .and_then(crate::common::game::assets::components::ImageFace::from_str);
        let cmd = ui_res.commands.spawn((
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
                ui_res
                    .commands
                    .entity(parent_entity)
                    .add_child(new_image_entity);
            }
        }
    }

    for script_data in ui_state.playtest_backup.scripts.drain(..) {
        let mut cmd = ui_res.commands.spawn(Name::new(script_data.name));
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
                ui_res
                    .commands
                    .entity(parent_entity)
                    .add_child(new_script_entity);
            }
        }
    }

    for texture_data in ui_state.playtest_backup.textures.drain(..) {
        let parsed = crate::common::game::assets::components::Texture::parse_content_id(
            &texture_data.id_string,
        );
        let cmd = ui_res.commands.spawn((
            Name::new(texture_data.name),
            crate::common::game::assets::components::Texture {
                asset_id: parsed.map(|(id, _)| id).unwrap_or(0),
                is_decal: parsed.map(|(_, decal)| decal).unwrap_or(false),
            },
        ));
        let new_texture_entity = cmd.id();
        if let Some(ref p_name) = texture_data.parent_name {
            if let Some(&parent_entity) = named_entities.get(p_name) {
                ui_res
                    .commands
                    .entity(parent_entity)
                    .add_child(new_texture_entity);
            }
        }
    }
    for sound_data in ui_state.playtest_backup.sounds.drain(..) {
        let cmd = ui_res.commands.spawn((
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
                ui_res
                    .commands
                    .entity(parent_entity)
                    .add_child(new_sound_entity);
            }
        }
    }

    for (entity, _, _, _, _, _, _, _, _, _, _, _) in queries.entities_query.iter() {
        ui_res.commands.entity(entity).try_remove::<(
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

    if let Some(gravity_val) = ui_state.playtest_backup.gravity.take() {
        if let Some(ref mut g) = ui_res.gravity {
            g.0 = gravity_val;
        }
    }
    if let Some(ps_val) = ui_state.playtest_backup.players_service.take() {
        if let Some(ref mut ps) = ui_res.players_service {
            **ps = ps_val.clone();
        }
        if let Ok(mut shared) = crate::studio::tools::SHARED_PLAYERS_SERVICE.write() {
            *shared = ps_val;
        }
    }
}
