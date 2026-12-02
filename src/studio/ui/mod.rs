pub mod assets;
pub mod indicator;
pub mod layout;
pub mod panels;
pub mod resources;
pub mod visuals;

use crate::common::game::bricks::components::Brick;
use crate::studio::tools::Selection;
use crate::studio::tools::ToolState;
use bevy::ecs::system::SystemParam;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiTextureHandle, egui};

pub use crate::common::core::performance::GraphicsSettings;
pub use assets::{StudioUiAssets, StudioUiTextureIds, setup_ui_assets};
pub use indicator::{
    CameraSpeedIndicator, FovIndicator, update_camera_fov, updatecameraspeedindicator,
};
pub use resources::{
    ActiveScriptEditor, CopiedEntityBuffer, FileDialogState, HierarchyDraggedEntity,
    SettingsWindow, StudioSettings, VrtxSaveSettings,
};
pub use visuals::configure_visuals;

pub(crate) fn line_numbers(cache: &mut Option<(usize, String)>, total_lines: usize) -> &str {
    if cache
        .as_ref()
        .map_or(true, |cached| cached.0 != total_lines)
    {
        let max_digit_width = total_lines.to_string().len();
        let mut text = String::with_capacity(total_lines * (max_digit_width + 1));
        for line in 1..=total_lines {
            text.push_str(&format!("{:>width$}\n", line, width = max_digit_width));
        }
        *cache = Some((total_lines, text));
    }
    cache.as_ref().unwrap().1.as_str()
}

#[derive(SystemParam)]
pub struct UiResources<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    pub materials: ResMut<
        'w,
        Assets<
            ExtendedMaterial<
                StandardMaterial,
                crate::common::game::bricks::studs::ShadowOpacityExtension,
            >,
        >,
    >,
    pub studs_materials: ResMut<
        'w,
        Assets<
            ExtendedMaterial<StandardMaterial, crate::common::game::bricks::studs::StudsExtension>,
        >,
    >,
    pub material_cache: ResMut<'w, crate::common::game::bricks::BrickMaterialCache>,
    pub studs_assets: Res<'w, crate::common::game::bricks::studs::StudsAssets>,
    pub surface_library: Option<Res<'w, crate::common::game::bricks::material::SurfaceLibrary>>,
    pub count: ResMut<'w, crate::common::game::bricks::data::BrickSpawnerCount>,
    pub snap_config: ResMut<'w, crate::studio::tools::SnapConfig>,
    pub history: ResMut<'w, crate::studio::tools::UndoRedoHistory>,
    pub action_writer: MessageWriter<'w, crate::studio::tools::UndoRedoAction>,
    pub physics_state: Res<'w, crate::common::game::physics::PhysicsSimulationState>,
    pub physics_action_writer:
        MessageWriter<'w, crate::common::game::physics::PhysicsSimulationAction>,
    pub gravity: Option<ResMut<'w, avian3d::prelude::Gravity>>,
    pub brick_colors:
        Query<'w, 's, &'static mut crate::common::game::bricks::components::BrickColor>,
    pub players_service: Option<ResMut<'w, crate::studio::tools::PlayersService>>,
    pub lighting_config: ResMut<'w, crate::client::sky::LightingConfig>,
    pub workspace_studs: ResMut<'w, crate::common::game::bricks::WorkspaceShowStuds>,
    pub show_audio: ResMut<'w, crate::studio::sound_icons::StudioShowAudio>,
    pub asset_status: Res<'w, crate::common::game::assets::status::AssetStatusCache>,
    pub explorer_cache: Local<'s, panels::explorer::ExplorerRowCache>,
    pub explorer_expanded: Local<'s, std::collections::HashSet<Entity>>,
}

#[derive(SystemParam)]
pub struct UiStateResources<'w> {
    pub next_tool: ResMut<'w, NextState<ToolState>>,
    pub current_tool: Res<'w, State<ToolState>>,
    pub ui_assets: Option<Res<'w, StudioUiAssets>>,
    pub texture_ids: ResMut<'w, StudioUiTextureIds>,
    pub cameraindicator: ResMut<'w, CameraSpeedIndicator>,
    pub fovindicator: ResMut<'w, FovIndicator>,
    pub diagnostics: Res<'w, bevy::diagnostic::DiagnosticsStore>,
    pub selection: ResMut<'w, Selection>,
    pub copiedbuffer: ResMut<'w, CopiedEntityBuffer>,
    pub dragged_entity: ResMut<'w, HierarchyDraggedEntity>,
    pub context_menu: ResMut<'w, crate::studio::tools::CanvasContextMenu>,
    pub hover_state: ResMut<'w, crate::studio::tools::HoverState>,
    pub settings_window: ResMut<'w, SettingsWindow>,
    pub graphics_settings: ResMut<'w, GraphicsSettings>,
    pub vrtx_save_settings: ResMut<'w, VrtxSaveSettings>,
    pub studio_settings: ResMut<'w, StudioSettings>,
    pub onboarding_state: Res<'w, State<crate::studio::tools::OnboardingState>>,
    pub next_onboarding_state: ResMut<'w, NextState<crate::studio::tools::OnboardingState>>,
    pub onboarding_data: ResMut<'w, crate::studio::ui::panels::onboarding::OnboardingData>,
    pub marquee_state: Res<'w, crate::studio::tools::MarqueeState>,
    pub play_processes: ResMut<'w, crate::studio::ui::resources::PlayInClientProcesses>,
    pub playtest_state: ResMut<'w, crate::client::PlaytestState>,
    pub playtest_backup: ResMut<'w, crate::studio::ui::resources::PlaytestBackup>,
    pub active_editor: ResMut<'w, ActiveScriptEditor>,
    pub file_dialog_state: ResMut<'w, FileDialogState>,
    pub output_panel: ResMut<'w, panels::output::OutputPanelState>,
    pub auth_flow: ResMut<'w, crate::studio::auth::StudioAuthFlow>,
    pub auth_store: ResMut<'w, crate::studio::auth::StudioAuthStore>,
    pub avatar_ui: ResMut<'w, crate::studio::avatar_display::AvatarUi>,
    pub publish_window: ResMut<'w, crate::studio::publish::PublishWindow>,
}

#[derive(SystemParam)]
pub struct UiQueries<'w, 's> {
    pub cameraquery: Query<
        'w,
        's,
        (
            &'static bevy::camera_controller::free_camera::FreeCamera,
            &'static mut bevy::camera_controller::free_camera::FreeCameraState,
        ),
    >,
    pub camera_projection_query: Query<'w, 's, &'static mut Projection, With<Camera3d>>,
    pub camera_transform_query: Query<'w, 's, &'static mut Transform, With<Camera3d>>,
    pub entities_query: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Transform,
            &'static Name,
            Option<&'static ChildOf>,
            Option<&'static Children>,
            Option<&'static Brick>,
            Option<&'static mut crate::common::game::bricks::components::BrickShapeComponent>,
            &'static GlobalTransform,
            Option<&'static Mesh3d>,
            Option<
                &'static MeshMaterial3d<
                    ExtendedMaterial<
                        StandardMaterial,
                        crate::common::game::bricks::studs::ShadowOpacityExtension,
                    >,
                >,
            >,
            Option<
                &'static MeshMaterial3d<
                    ExtendedMaterial<
                        StandardMaterial,
                        crate::common::game::bricks::studs::StudsExtension,
                    >,
                >,
            >,
            Option<&'static mut crate::common::game::bricks::components::BrickPhysics>,
        ),
        Without<Camera3d>,
    >,
    pub explorer_query: Query<
        'w,
        's,
        (
            Entity,
            &'static Name,
            Option<&'static ChildOf>,
            Option<&'static Children>,
            Option<&'static Brick>,
            Option<&'static crate::scripting::ecs::ServerScript>,
            Option<&'static crate::scripting::ecs::LocalScript>,
            Option<&'static crate::scripting::ecs::ModuleScript>,
            Option<&'static crate::common::game::assets::components::Image>,
            Option<&'static crate::common::game::assets::components::Texture>,
            Option<&'static crate::common::game::assets::components::Mesh>,
            Option<&'static crate::common::game::assets::components::Sound>,
        ),
        Without<Camera3d>,
    >,
    pub image_entities_query: Query<
        'w,
        's,
        (
            Entity,
            &'static Name,
            Option<&'static ChildOf>,
            Option<&'static crate::common::game::assets::components::Image>,
        ),
        Without<Camera3d>,
    >,
    pub replicated_images_query: Query<
        'w,
        's,
        Entity,
        (
            With<crate::common::game::assets::components::Image>,
            With<lightyear::prelude::Replicate>,
        ),
    >,
    pub studs_query: Query<'w, 's, &'static crate::common::game::bricks::components::BrickStuds>,
    pub brick_materials:
        Query<'w, 's, &'static crate::common::game::bricks::components::BrickMaterial>,
    pub mesh_asset_query: Query<'w, 's, &'static crate::common::game::assets::components::Mesh>,
    pub texture_asset_query:
        Query<'w, 's, &'static crate::common::game::assets::components::Texture>,
    pub sound_asset_query: Query<'w, 's, &'static crate::common::game::assets::components::Sound>,
    pub explorer_changes: Query<
        'w,
        's,
        (),
        Or<(
            Added<Name>,
            Changed<Name>,
            Added<ChildOf>,
            Changed<ChildOf>,
            Added<Children>,
            Changed<Children>,
            Added<Brick>,
            Added<crate::scripting::ecs::ServerScript>,
            Added<crate::scripting::ecs::LocalScript>,
            Added<crate::scripting::ecs::ModuleScript>,
            Added<crate::common::game::assets::components::Image>,
            Added<crate::common::game::assets::components::Texture>,
            Added<crate::common::game::assets::components::Mesh>,
            Added<crate::common::game::assets::components::Sound>,
        )>,
    >,
    pub removed_children: RemovedComponents<'w, 's, Children>,
    pub removed_child_of: RemovedComponents<'w, 's, ChildOf>,
    pub removed_brick: RemovedComponents<'w, 's, Brick>,
    pub removed_images: RemovedComponents<'w, 's, crate::common::game::assets::components::Image>,
    pub removed_textures:
        RemovedComponents<'w, 's, crate::common::game::assets::components::Texture>,
    pub removed_meshes: RemovedComponents<'w, 's, crate::common::game::assets::components::Mesh>,
    pub removed_sounds: RemovedComponents<'w, 's, crate::common::game::assets::components::Sound>,
    pub playtest_client_query:
        Query<'w, 's, Entity, With<crate::studio::ui::resources::InEditorPlaytestClient>>,
    pub playtest_players: Query<'w, 's, Entity, With<crate::common::net::components::Player>>,
    pub playtest_cameras: Query<'w, 's, Entity, With<crate::client::player::PlayerCamera>>,
    pub playtest_visuals: Query<'w, 's, Entity, With<crate::client::PlayerVisualChild>>,
}

#[allow(deprecated)]
pub fn studio_ui(
    mut contexts: EguiContexts,
    mut ui_res: UiResources,
    mut ui_state: UiStateResources<'_>,
    mut queries: UiQueries<'_, '_>,
) {
    let Some(assets) = &ui_state.ui_assets else {
        return;
    };

    let thumb_empty_tex = *ui_state.texture_ids.thumb_empty_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.thumb_empty.clone()))
    });
    let thumb_baseplate_tex = *ui_state
        .texture_ids
        .thumb_baseplate_tex
        .get_or_insert_with(|| {
            contexts.add_image(EguiTextureHandle::Strong(assets.thumb_baseplate.clone()))
        });
    let move_tex = *ui_state.texture_ids.move_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.move_icon.clone()))
    });
    let rotate_tex = *ui_state.texture_ids.rotate_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.rotate_icon.clone()))
    });
    let scale_tex = *ui_state.texture_ids.scale_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.scale_icon.clone()))
    });
    let add_tex = *ui_state.texture_ids.add_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.add_icon.clone()))
    });
    let workspace_tex = *ui_state.texture_ids.workspace_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.workspace_icon.clone()))
    });
    let brick_tex = *ui_state.texture_ids.brick_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.brick_icon.clone()))
    });
    let players_tex = *ui_state.texture_ids.players_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.players_icon.clone()))
    });
    let lighting_tex = *ui_state.texture_ids.lighting_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.lighting_icon.clone()))
    });
    let play_tex = *ui_state.texture_ids.play_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.play_icon.clone()))
    });
    let playc_tex = *ui_state.texture_ids.playc_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.playc_icon.clone()))
    });
    let stopp_tex = *ui_state.texture_ids.stopp_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.stopp_icon.clone()))
    });
    let script_tex = *ui_state.texture_ids.script_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.script_icon.clone()))
    });
    let localscript_tex = *ui_state.texture_ids.localscript_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.localscript_icon.clone()))
    });
    let modulescript_tex = *ui_state
        .texture_ids
        .modulescript_tex
        .get_or_insert_with(|| {
            contexts.add_image(EguiTextureHandle::Strong(assets.modulescript_icon.clone()))
        });
    let image_tex = *ui_state.texture_ids.image_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.image_icon.clone()))
    });
    let mesh_tex = *ui_state.texture_ids.mesh_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.mesh_icon.clone()))
    });
    let texture_tex = *ui_state.texture_ids.texture_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.texture_icon.clone()))
    });
    let sound_tex = *ui_state.texture_ids.sound_tex.get_or_insert_with(|| {
        contexts.add_image(EguiTextureHandle::Strong(assets.sound_icon.clone()))
    });

    let studio_avatar_tex = if let Some(handle) = ui_state.avatar_ui.image_handle.clone() {
        if ui_state.avatar_ui.avatar_tex_id.is_none() {
            let tex = contexts.add_image(EguiTextureHandle::Strong(handle));
            ui_state.avatar_ui.avatar_tex_id = Some(tex);
        }
        ui_state.avatar_ui.avatar_tex_id
    } else {
        ui_state.avatar_ui.avatar_tex_id = None;
        None
    };
    let studio_auth_creds = ui_state.auth_store.credentials.clone();

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    ctx.set_visuals(egui::Visuals::light());

    let onboarding_active =
        *ui_state.onboarding_state.get() != crate::studio::tools::OnboardingState::Inactive;

    if ui_state.playtest_state.active {
        egui::Area::new(egui::Id::new("stop_playtest_overlay"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 10.0))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(egui::Color32::from_rgba_unmultiplied(61, 61, 61, 200))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(16, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let stop_btn = ui.add(
                                egui::Button::new(
                                    egui::RichText::new("Stop playtest")
                                        .color(egui::Color32::WHITE)
                                        .strong()
                                        .size(14.0)
                                )
                                .fill(egui::Color32::from_rgb(190, 60, 60))
                            );
                            if stop_btn.clicked() {
                                ui_state.playtest_state.active = false;

                                crate::app::server::bootstrap::request_playtest_server_shutdown();

                                for e in queries.playtest_client_query.iter() {
                                    ui_res.commands.trigger(lightyear::prelude::client::Disconnect { entity: e });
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

                                for (entity, _, name, child_of_opt, _, brick_opt, _, _, _, _, _, _) in queries.entities_query.iter() {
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
                                    let new_entity = crate::common::game::bricks::data::spawn_from_data(&mut ui_res.commands, &brick_data);
                                    named_entities.insert(name, new_entity);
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
                                            ui_res.commands.entity(parent_entity).add_child(new_script_entity);
                                        }
                                    }
                                }

                                for image_data in ui_state.playtest_backup.images.drain(..) {
                                    let face = image_data.face.as_deref().and_then(crate::common::game::assets::components::ImageFace::from_str);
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
                                            ui_res.commands.entity(parent_entity).add_child(new_image_entity);
                                        }
                                    }
                                }

                                let mut restored_meshes: Vec<(Entity, u32)> = Vec::new();
                                for mesh_data in ui_state.playtest_backup.meshes.drain(..) {
                                    let cmd = ui_res.commands.spawn((
                                        mesh_data.transform,
                                        Name::new(mesh_data.name.clone()),
                                        crate::common::game::assets::components::Mesh {
                                            asset_id: mesh_data.asset_id,
                                            normalize: mesh_data.normalize,
                                        },
                                        crate::common::game::bricks::components::BrickPhysics {
                                            enabled: mesh_data.physics_enabled,
                                            bounciness: mesh_data.bounciness,
                                            player_can_collide: mesh_data.player_can_collide,
                                            friction: mesh_data.friction,
                                            gravity_scale: mesh_data.gravity_scale,
                                            mass: mesh_data.mass,
                                        },
                                        avian3d::prelude::CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
                                        Pickable::default(),
                                        Visibility::Visible,
                                    ));
                                    let new_mesh_entity = cmd.id();
                                    named_entities.insert(mesh_data.name, new_mesh_entity);
                                    restored_meshes.push((new_mesh_entity, mesh_data.asset_id));
                                    if let Some(ref p_name) = mesh_data.parent_name {
                                        if let Some(&parent_entity) = named_entities.get(p_name) {
                                            ui_res.commands.entity(parent_entity).add_child(new_mesh_entity);
                                        }
                                    }
                                }

                                let mut textured_meshes = std::collections::HashSet::new();
                                for texture_data in ui_state.playtest_backup.textures.drain(..) {
                                    let parsed = crate::common::game::assets::components::Texture::parse_content_id(&texture_data.id_string);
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
                                            ui_res.commands.entity(parent_entity).add_child(new_texture_entity);
                                            textured_meshes.insert(parent_entity);
                                        }
                                    }
                                }
                                for (mesh_entity, mesh_asset_id) in restored_meshes {
                                    if !textured_meshes.contains(&mesh_entity) {
                                        let texture_entity = ui_res.commands
                                            .spawn((
                                                Name::new("Texture"),
                                                crate::common::game::assets::components::Texture {
                                                    asset_id: mesh_asset_id,
                                                    is_decal: false,
                                                },
                                            ))
                                            .id();
                                        ui_res.commands.entity(mesh_entity).add_child(texture_entity);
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
                                            ui_res.commands.entity(parent_entity).add_child(new_sound_entity);
                                        }
                                    }
                                }

                                for (entity, _, _, _, _, _, _, _, _, _, _, _) in queries.entities_query.iter() {
                                    ui_res.commands.entity(entity).remove::<(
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
                        });
                    });
            });
        return;
    }

    let frame = egui::Frame::NONE
        .fill(egui::Color32::from_rgb(245, 246, 247))
        .inner_margin(egui::Margin::same(0));

    let camera_transform_val = queries.camera_transform_query.iter().next().map(|t| *t);

    let mut layout = layout::StudioLayout::load(ctx);
    let top_bar_res = egui::Panel::top("topbar").frame(frame).show(ctx, |ui| {
        panels::draw_top_bar(
            ui,
            &mut ui_state.next_tool,
            &ui_state.current_tool,
            &mut ui_res.commands,
            &mut ui_res.meshes,
            &mut ui_res.materials,
            &mut ui_res.studs_materials,
            &ui_res.studs_assets,
            &mut ui_res.count,
            &mut ui_res.snap_config,
            move_tex,
            rotate_tex,
            scale_tex,
            add_tex,
            play_tex,
            playc_tex,
            stopp_tex,
            image_tex,
            mesh_tex,
            sound_tex,
            brick_tex,
            script_tex,
            localscript_tex,
            modulescript_tex,
            &ui_state.diagnostics,
            camera_transform_val.as_ref(),
            &mut ui_res.action_writer,
            &mut ui_res.history,
            *ui_res.physics_state,
            &mut ui_res.physics_action_writer,
            &mut ui_state.settings_window,
            &mut ui_state.graphics_settings,
            &mut ui_res.lighting_config,
            &mut ui_res.gravity,
            &mut queries.camera_transform_query,
            &mut queries.entities_query,
            &mut ui_state.onboarding_data,
            &mut ui_state.play_processes,
            &mut ui_state.playtest_state,
            &mut ui_state.playtest_backup,
            &queries.playtest_client_query,
            &mut ui_state.selection,
            &queries.explorer_query,
            onboarding_active,
            &mut ui_res.players_service,
            &ui_state.file_dialog_state,
            &queries.studs_query,
            &ui_res.brick_colors,
            &queries.brick_materials,
            &queries.mesh_asset_query,
            &mut ui_res.workspace_studs,
            &mut ui_res.show_audio,
            &queries.image_entities_query,
            &queries.replicated_images_query,
            &mut ui_state.copiedbuffer,
            &queries.texture_asset_query,
            &queries.sound_asset_query,
            studio_auth_creds.clone(),
            studio_avatar_tex,
            &mut *ui_state.publish_window,
            &mut layout,
        );
    });
    let workspace_rect = ctx.available_rect();

    let panel_layout = layout.show(
        ctx,
        workspace_rect,
        !onboarding_active,
        |kind, ui| match kind {
            layout::PanelKind::Explorer => {
                ui.add_enabled_ui(!onboarding_active, |ui| {
                    let explorer_changed = !queries.explorer_changes.is_empty()
                        || !queries.removed_children.is_empty()
                        || !queries.removed_child_of.is_empty()
                        || !queries.removed_brick.is_empty()
                        || !queries.removed_images.is_empty()
                        || !queries.removed_textures.is_empty()
                        || !queries.removed_meshes.is_empty()
                        || !queries.removed_sounds.is_empty();
                    panels::draw_explorer(
                        ui,
                        &mut ui_res.commands,
                        &mut ui_state.selection,
                        &queries.explorer_query,
                        &queries.entities_query,
                        &mut ui_state.copiedbuffer,
                        &mut ui_state.dragged_entity,
                        &mut ui_res.history,
                        &mut ui_state.active_editor,
                        workspace_tex,
                        brick_tex,
                        players_tex,
                        lighting_tex,
                        script_tex,
                        localscript_tex,
                        modulescript_tex,
                        image_tex,
                        mesh_tex,
                        texture_tex,
                        sound_tex,
                        &queries.studs_query,
                        &ui_res.brick_colors,
                        &queries.brick_materials,
                        &queries.mesh_asset_query,
                        &queries.texture_asset_query,
                        &queries.sound_asset_query,
                        &mut ui_res.explorer_cache,
                        &mut ui_res.explorer_expanded,
                        explorer_changed,
                    );
                });
            }
            layout::PanelKind::Properties => {
                let has_entity_properties = ui_state.selection.entities.iter().any(|&entity| {
                    queries
                        .entities_query
                        .get(entity)
                        .is_ok_and(|(_, _, _, _, _, brick, _, _, _, _, _, _)| brick.is_some())
                        || queries.explorer_query.get(entity).is_ok_and(
                            |(
                                _,
                                _,
                                _,
                                _,
                                _,
                                server,
                                local,
                                module,
                                image,
                                texture,
                                mesh,
                                sound,
                            )| {
                                server.is_some()
                                    || local.is_some()
                                    || module.is_some()
                                    || image.is_some()
                                    || texture.is_some()
                                    || mesh.is_some()
                                    || sound.is_some()
                            },
                        )
                });
                ui.add_enabled_ui(!onboarding_active, |ui| {
                    if has_entity_properties {
                        egui::ScrollArea::vertical()
                            .id_source("properties_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let current_uid = ui_state
                                    .auth_store
                                    .credentials
                                    .clone()
                                    .map(|creds| creds.uid);
                                panels::draw_properties(
                                    ui,
                                    &ui_state.selection.entities,
                                    &mut ui_res.commands,
                                    &mut queries.entities_query,
                                    &mut ui_res.brick_colors,
                                    &mut ui_res.materials,
                                    &mut ui_res.studs_materials,
                                    &mut ui_res.material_cache,
                                    &ui_res.studs_assets,
                                    ui_res.surface_library.as_deref(),
                                    &queries.explorer_query,
                                    &queries.texture_asset_query,
                                    &mut ui_state.active_editor,
                                    &queries.studs_query,
                                    &queries.brick_materials,
                                    &ui_res.workspace_studs,
                                    &ui_res.asset_status,
                                    current_uid,
                                );
                            });
                    } else if ui_state.selection.workspace_selected {
                        egui::ScrollArea::vertical()
                            .id_source("properties_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                panels::draw_workspace_properties(
                                    ui,
                                    &mut ui_res.gravity,
                                    &mut ui_res.workspace_studs,
                                );
                            });
                    } else if ui_state.selection.players_selected {
                        egui::ScrollArea::vertical()
                            .id_source("properties_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                panels::draw_players_properties(ui, &mut ui_res.players_service);
                            });
                    } else if ui_state.selection.lighting_selected {
                        egui::ScrollArea::vertical()
                            .id_source("properties_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                panels::draw_lighting_properties(ui, &mut ui_res.lighting_config);
                            });
                    } else {
                        ui.label(
                            egui::RichText::new("Select an object to view its properties.").weak(),
                        );
                    }
                });
            }
            layout::PanelKind::Output => panels::draw_output(ui, &mut ui_state.output_panel),
        },
    );
    if !panel_layout.is_shown(layout::PanelKind::Explorer) {
        ui_res.explorer_cache.dirty = true;
    }
    layout.save(ctx);

    if ui_state.settings_window.open {
        panels::draw_settings_window(
            ctx,
            &mut ui_state.settings_window,
            &mut ui_state.graphics_settings,
            &mut ui_state.vrtx_save_settings,
            &mut ui_state.studio_settings,
            &mut *ui_state.auth_flow,
            &mut *ui_state.auth_store,
        );
    }

    if ui_state.publish_window.open {
        let publish_ukey = studio_auth_creds
            .as_ref()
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
                    for (
                        entity,
                        transform,
                        name,
                        _,
                        _,
                        brick_opt,
                        shape_opt,
                        _,
                        _,
                        mat_opt,
                        studs_mat_opt,
                        phys_opt,
                    ) in queries.entities_query.iter()
                    {
                        if brick_opt.is_some() {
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
                            bricks_data.push(crate::common::core::vrtx::VrtxBrick {
                                name: name.to_string(),
                                transform: *transform,
                                shape,
                                color: current_color,
                                physics_enabled,
                                bounciness,
                                player_can_collide,
                                friction,
                                gravity_scale,
                                mass,
                                show_studs: queries.studs_query.get(entity).map(|s| s.enabled).unwrap_or(true),
                                material: queries.brick_materials.get(entity).copied().unwrap_or(crate::common::game::bricks::components::BrickMaterial::SmoothPlastic),
                            });
                        }
                    }
                    let mut scripts_data = Vec::new();
                    for (_entity, name, child_of_opt, _, _, s_opt, l_opt, m_opt, _, _, _, _) in
                        queries.explorer_query.iter()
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
                                transform,
                            });
                        }
                    }
                    let mut meshes_data = Vec::new();
                    for (_entity, name, child_of_opt, _, _, _, _, _, _, _, mesh_opt, _) in
                        queries.explorer_query.iter()
                    {
                        if let Some(mesh) = mesh_opt {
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
                            contact_shadows: ui_state.graphics_settings.contact_shadows,
                            bloom: ui_state.graphics_settings.bloom,
                            show_studs: ui_res.workspace_studs.enabled,
                        },
                        lighting: crate::common::core::vrtx::VrtxLighting::from(
                            &*ui_res.lighting_config,
                        ),
                        players,
                        camera_transform: cam_transform,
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

    let mut pointer_over_ui = false;
    if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
        pointer_over_ui = top_bar_res.response.rect.contains(pos)
            || panel_layout.dragging
            || panel_layout.rects.iter().any(|rect| rect.contains(pos))
            || ctx.is_pointer_over_area();
    }

    indicator::draw_indicator(
        ctx,
        &mut ui_state.cameraindicator,
        &mut queries.cameraquery,
        pointer_over_ui,
    );
    indicator::draw_fov_indicator(
        ctx,
        &mut ui_state.fovindicator,
        &mut queries.camera_projection_query,
        pointer_over_ui,
    );

    if let (Some(entity), Some(pos)) =
        (ui_state.context_menu.entity, ui_state.context_menu.position)
    {
        let mut open_status = true;

        let inner_res = egui::Area::new(egui::Id::new("hahasosigma"))
            .fixed_pos(egui::pos2(pos.x, pos.y))
            .show(ctx, |ui| {
                let frame = egui::Frame::menu(ui.style());
                frame.show(ui, |ui| {
                    ui.set_min_width(120.0);
                    panels::draw_entity_context_menu(
                        ui,
                        entity,
                        &mut ui_res.commands,
                        &mut ui_state.selection,
                        &mut ui_state.copiedbuffer,
                        &queries.entities_query,
                        &mut ui_res.history,
                        &queries.studs_query,
                        &ui_res.brick_colors,
                        &queries.brick_materials,
                        &queries.mesh_asset_query,
                        &queries.texture_asset_query,
                        &queries.sound_asset_query,
                    )
                })
            });

        let clicked_button = inner_res.inner.inner;
        if clicked_button {
            open_status = false;
        }

        if !ui_state.context_menu.just_opened && ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(mouse_pos) = ctx.pointer_interact_pos() {
                if !inner_res.response.rect.contains(mouse_pos) {
                    open_status = false;
                }
            }
        }

        ui_state.context_menu.just_opened = false;

        if !open_status {
            ui_state.context_menu.entity = None;
            ui_state.context_menu.position = None;
        }
    }

    let mut script_editor_rect = None;
    if !ui_state.active_editor.open_entities.is_empty() {
        if ui_state.active_editor.entity.is_none() {
            ui_state.active_editor.entity = ui_state.active_editor.open_entities.first().copied();
        }

        if let Some(active_entity) = ui_state.active_editor.entity {
            let mut script_found = false;
            let mut current_source = String::new();

            if let Ok((_, _, _, _, _, server_opt, local_opt, module_opt, _, _, _, _)) =
                queries.explorer_query.get(active_entity)
            {
                if let Some(ref script) = server_opt {
                    current_source = script.code.clone();
                    script_found = true;
                } else if let Some(ref script) = local_opt {
                    current_source = script.code.clone();
                    script_found = true;
                } else if let Some(ref script) = module_opt {
                    current_source = script.code.clone();
                    script_found = true;
                }
            }

            if script_found {
                let bg_color = egui::Color32::from_rgb(255, 255, 255);
                let tab_bar_color = egui::Color32::from_rgb(240, 241, 242);
                let active_tab_color = egui::Color32::from_rgb(255, 255, 255);
                let border_color = egui::Color32::from_rgb(212, 212, 212);

                let mut should_close_tab = None;
                let mut should_save = false;
                let mut active_tab_rect = None;

                let last_change_id = egui::Id::new(("last_change", active_entity));
                let current_time = ctx.input(|i| i.time);

                let mut state = ctx.data_mut(|d| {
                    d.get_temp::<(f64, String, Option<String>, bool, Option<(usize, String)>)>(
                        last_change_id,
                    )
                    .unwrap_or((
                        -1.0,
                        current_source.clone(),
                        None,
                        true,
                        None,
                    ))
                });

                if current_source != state.1 {
                    state.0 = current_time;
                    state.1 = current_source.clone();
                    state.3 = true;
                }

                if state.3 && current_time - state.0 >= 0.8 {
                    let compiler = mlua::chunk::Compiler::default();
                    state.2 = match compiler.compile(&state.1) {
                        Ok(_) => None,
                        Err(e) => {
                            let err_msg = e.to_string();
                            let clean_msg = if err_msg.contains("[string ") {
                                let parts: Vec<&str> = err_msg.splitn(3, ':').collect();
                                if parts.len() >= 3 {
                                    format!("Line {}: {}", parts[1].trim(), parts[2].trim())
                                } else {
                                    err_msg.clone()
                                }
                            } else {
                                err_msg.clone()
                            };
                            Some(clean_msg)
                        }
                    };
                    state.3 = false;
                }

                let compile_error = state.2.clone();

                let panel_res = egui::CentralPanel::default()
                    .frame(egui::Frame::none()
                        .fill(egui::Color32::TRANSPARENT)
                        .inner_margin(egui::Margin {
                            left: 12,
                            right: 12,
                            top: 12,
                            bottom: 12,
                        }))
                    .show(ctx, |ui| {
                        ui.style_mut().visuals = egui::Visuals::light();

                        egui::Frame::none()
                            .fill(bg_color)
                            .stroke(egui::Stroke::new(1.0, border_color))
                            .corner_radius(8.0)
                            .show(ui, |ui| {
                                ui.vertical(|ui| {
                                    let tab_height = 36.0;
                                    let bar_res = egui::Frame::none()
                                        .fill(tab_bar_color)
                                        .corner_radius(egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 })
                                        .inner_margin(egui::Margin { left: 8, right: 8, top: 4, bottom: 0 })
                                        .show(ui, |ui| {
                                            ui.set_height(tab_height);
                                            ui.horizontal(|ui| {
                                                ui.set_height(tab_height);
                                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Max), |ui| {
                                                    let open_entities_cloned = ui_state.active_editor.open_entities.clone();
                                                    for &open_entity in &open_entities_cloned {
                                                        let is_active = ui_state.active_editor.entity == Some(open_entity);
                                                        let open_script_name = queries
                                                            .explorer_query
                                                            .get(open_entity)
                                                            .map(|(_, name, _, _, _, _, _, _, _, _, _, _)| name.as_str().to_string())
                                                            .unwrap_or_else(|_| "Script".to_string());

                                                        let (is_local_tab, is_module_tab) = queries
                                                            .explorer_query
                                                            .get(open_entity)
                                                            .map(|(_, _, _, _, _, _, local_opt, module_opt, _, _, _, _)| {
                                                                (local_opt.is_some(), module_opt.is_some())
                                                            })
                                                            .unwrap_or((false, false));

                                                        let tab_icon = if is_module_tab {
                                                            modulescript_tex
                                                        } else if is_local_tab {
                                                            localscript_tex
                                                        } else {
                                                            script_tex
                                                        };

                                                        let tab_rect_id = ui.make_persistent_id(("tab_rect", open_entity));
                                                        let last_rect = ui.data_mut(|d| d.get_temp::<egui::Rect>(tab_rect_id));

                                                        let is_hovered = if let Some(rect) = last_rect {
                                                            ui.rect_contains_pointer(rect)
                                                        } else {
                                                            false
                                                        };

                                                        let fill_color = if is_active {
                                                            active_tab_color
                                                        } else if is_hovered {
                                                            egui::Color32::from_rgb(225, 226, 227)
                                                        } else {
                                                            tab_bar_color
                                                        };

                                                        let frame_res = egui::Frame::none()
                                                            .fill(fill_color)
                                                            .stroke(if is_active {
                                                                egui::Stroke::new(1.0, border_color)
                                                            } else {
                                                                egui::Stroke::NONE
                                                            })
                                                            .corner_radius(if is_active {
                                                                egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }
                                                            } else if is_hovered {
                                                                egui::CornerRadius { nw: 6, ne: 6, sw: 0, se: 0 }
                                                            } else {
                                                                egui::CornerRadius { nw: 0, ne: 0, sw: 0, se: 0 }
                                                            })
                                                            .inner_margin(egui::Margin { left: 10, right: 6, top: 6, bottom: 6 })
                                                            .show(ui, |ui| {
                                                                ui.horizontal(|ui| {
                                                                    ui.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);

                                                                    let tab_click = ui.horizontal(|ui| {
                                                                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 0.0);
                                                                        ui.add(egui::Image::new((tab_icon, egui::vec2(14.0, 14.0))));
                                                                        let label = ui.add(egui::Label::new(
                                                                            egui::RichText::new(&open_script_name)
                                                                                .strong()
                                                                                .size(13.0)
                                                                                .color(if is_active { egui::Color32::BLACK } else { egui::Color32::from_rgb(120, 120, 120) })
                                                                        ).sense(egui::Sense::click()));
                                                                        label.clicked()
                                                                    }).inner;

                                                                    if tab_click {
                                                                        ui_state.active_editor.entity = Some(open_entity);
                                                                    }

                                                                    let close_btn = ui.add(
                                                                        egui::Button::new(
                                                                            egui::RichText::new("x")
                                                                                .size(14.0)
                                                                                .color(egui::Color32::from_rgb(140, 140, 140))
                                                                        )
                                                                        .frame(false)
                                                                    );
                                                                    if close_btn.clicked() {
                                                                        should_close_tab = Some(open_entity);
                                                                    }
                                                                });
                                                            });

                                                        let tab_rect = frame_res.response.rect;
                                                        ui.data_mut(|d| d.insert_temp(tab_rect_id, tab_rect));

                                                        if is_active {
                                                            active_tab_rect = Some(tab_rect);

                                                            let erase_stroke = egui::Stroke::new(1.5, active_tab_color);
                                                            ui.painter().line_segment(
                                                                [egui::pos2(tab_rect.min.x + 1.0, tab_rect.max.y - 0.5), egui::pos2(tab_rect.max.x - 1.0, tab_rect.max.y - 0.5)],
                                                                erase_stroke,
                                                            );
                                                        }
                                                        ui.add_space(2.0);
                                                    }
                                                });

                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.add_space(8.0);
                                                    if ui.button("Close Editor").clicked() {
                                                        ui_state.active_editor.entity = None;
                                                        ui_state.active_editor.open_entities.clear();
                                                    }
                                                    if ui.button("Save").clicked() {
                                                        should_save = true;
                                                    }
                                                });
                                            });
                                        });

                                    let bar_rect = bar_res.response.rect;
                                    let line_y = bar_rect.max.y;
                                    let line_stroke = egui::Stroke::new(1.0, border_color);

                                    if let Some(tab_rect) = active_tab_rect {
                                        if tab_rect.min.x > bar_rect.min.x {
                                            ui.painter().line_segment(
                                                [egui::pos2(bar_rect.min.x, line_y), egui::pos2(tab_rect.min.x, line_y)],
                                                line_stroke,
                                            );
                                        }
                                        if bar_rect.max.x > tab_rect.max.x {
                                            ui.painter().line_segment(
                                                [egui::pos2(tab_rect.max.x, line_y), egui::pos2(bar_rect.max.x, line_y)],
                                                line_stroke,
                                            );
                                        }
                                    } else {
                                        ui.painter().line_segment(
                                            [egui::pos2(bar_rect.min.x, line_y), egui::pos2(bar_rect.max.x, line_y)],
                                            line_stroke,
                                        );
                                    }

                                    ui.add_space(4.0);

                                    if let Some(err) = &compile_error {
                                        egui::Frame::none()
                                            .fill(egui::Color32::from_rgb(253, 236, 236))
                                            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(245, 186, 186)))
                                            .inner_margin(egui::Margin::symmetric(16, 8))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new("Error:").strong().color(egui::Color32::from_rgb(190, 60, 60)));
                                                    ui.label(egui::RichText::new(err)
                                                        .color(egui::Color32::from_rgb(190, 60, 60))
                                                        .strong()
                                                        .size(13.0)
                                                    );
                                                });
                                            });
                                        ui.add_space(4.0);
                                    }

                                    let theme = egui_extras::syntax_highlighting::CodeTheme::from_memory(ui.ctx(), ui.style());
                                    let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                        let mut layout_job = egui_extras::syntax_highlighting::highlight(
                                            ui.ctx(),
                                            ui.style(),
                                            &theme,
                                            buf.as_str(),
                                            "lua",
                                        );
                                        layout_job.wrap.max_width = wrap_width;
                                        ui.fonts_mut(|f| f.layout_job(layout_job))
                                    };

                                    egui::ScrollArea::both()
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            egui::Frame::none()
                                                .inner_margin(egui::Margin::symmetric(16, 12))
                                                .show(ui, |ui| {
                                                    ui.horizontal_top(|ui| {
                                                        let total_lines = current_source.split('\n').count();
                                                        let line_numbers_text = line_numbers(&mut state.4, total_lines);

                                                        ui.add(
                                                            egui::Label::new(
                                                                egui::RichText::new(line_numbers_text)
                                                                    .font(egui::FontId::new(14.0, egui::FontFamily::Monospace))
                                                                    .color(egui::Color32::from_rgb(140, 140, 140))
                                                            )
                                                        );

                                                        ui.add_space(8.0);

                                                        let editor = egui::TextEdit::multiline(&mut current_source)
                                                            .id_source(active_entity)
                                                            .font(egui::FontId::new(14.0, egui::FontFamily::Monospace))
                                                            .code_editor()
                                                            .frame(egui::Frame::none())
                                                            .desired_width(f32::INFINITY)
                                                            .layouter(&mut layouter);
                                                        ui.add(editor);
                                                    });
                                                });
                                        });

                                    let ctrl = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);
                                    if ctrl && ui.input(|i| i.key_pressed(egui::Key::W)) {
                                        should_close_tab = Some(active_entity);
                                    }
                                    if ctrl && ui.input(|i| i.key_pressed(egui::Key::S)) {
                                        should_save = true;
                                    }
                                });
                            });
                    });

                ctx.data_mut(|d| d.insert_temp(last_change_id, state));
                script_editor_rect = Some(panel_res.response.rect);

                if let Some(entity_to_close) = should_close_tab {
                    ui_state
                        .active_editor
                        .open_entities
                        .retain(|&e| e != entity_to_close);
                    if ui_state.active_editor.entity == Some(entity_to_close) {
                        ui_state.active_editor.entity =
                            ui_state.active_editor.open_entities.last().copied();
                    }
                }

                let mut source_changed = false;
                if let Ok((_, _, _, _, _, server_opt, local_opt, module_opt, _, _, _, _)) =
                    queries.explorer_query.get(active_entity)
                {
                    if let Some(ref script) = server_opt {
                        if script.code != current_source {
                            source_changed = true;
                        }
                    } else if let Some(ref script) = local_opt {
                        if script.code != current_source {
                            source_changed = true;
                        }
                    } else if let Some(ref script) = module_opt {
                        if script.code != current_source {
                            source_changed = true;
                        }
                    }
                }

                if source_changed {
                    if let Ok((_, _, _, _, _, server_opt, local_opt, module_opt, _, _, _, _)) =
                        queries.explorer_query.get(active_entity)
                    {
                        if let Ok(mut e_cmd) = ui_res.commands.get_entity(active_entity) {
                            if let Some(server_script) = server_opt {
                                e_cmd.insert(crate::scripting::ecs::ServerScript {
                                    code: current_source.clone(),
                                    enabled: server_script.enabled,
                                    started: false,
                                    running_code: String::new(),
                                });
                            } else if let Some(local_script) = local_opt {
                                e_cmd.insert(crate::scripting::ecs::LocalScript {
                                    code: current_source.clone(),
                                    enabled: local_script.enabled,
                                    started: false,
                                    running_code: String::new(),
                                });
                            } else if module_opt.is_some() {
                                e_cmd.insert(crate::scripting::ecs::ModuleScript {
                                    code: current_source.clone(),
                                });
                            }
                        }
                    }
                }
            } else {
                ui_state
                    .active_editor
                    .open_entities
                    .retain(|&e| e != active_entity);
                ui_state.active_editor.entity =
                    ui_state.active_editor.open_entities.first().copied();
            }
        }
    }

    let mut is_hovering_ui = false;
    if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
        if top_bar_res.response.rect.contains(pos) || panel_layout.dragging {
            is_hovering_ui = true;
        }
        if panel_layout.rects.iter().any(|rect| rect.contains(pos)) {
            is_hovering_ui = true;
        }
        if let Some(rect) = script_editor_rect {
            if rect.contains(pos) {
                is_hovering_ui = true;
            }
        }
        if ctx.is_pointer_over_area() {
            is_hovering_ui = true;
        }
    }
    ui_state.hover_state.is_hovering_ui = is_hovering_ui;

    if *ui_state.onboarding_state.get() != crate::studio::tools::OnboardingState::Inactive {
        panels::draw_onboarding(
            ctx,
            &mut ui_state.next_onboarding_state,
            &ui_state.onboarding_state,
            &mut ui_state.onboarding_data,
            &mut ui_res.commands,
            &mut ui_res.meshes,
            &mut ui_res.studs_materials,
            &ui_res.studs_assets,
            &mut ui_res.count,
            &mut ui_res.lighting_config,
            thumb_empty_tex,
            thumb_baseplate_tex,
            &ui_state.file_dialog_state,
            &mut *ui_state.auth_flow,
            &mut *ui_state.auth_store,
        );

        ui_state.hover_state.is_hovering_ui = true;
    }

    if ui_state.marquee_state.active {
        egui::Area::new(egui::Id::new("marquee_overlay"))
            .interactable(false)
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(ctx, |ui| {
                if let (Some(start), Some(end)) = (
                    ui_state.marquee_state.start_pos,
                    ui_state.marquee_state.current_pos,
                ) {
                    let rect = egui::Rect::from_two_pos(
                        egui::pos2(start.x, start.y),
                        egui::pos2(end.x, end.y),
                    );
                    ui.painter().rect_filled(
                        rect,
                        0.0,
                        egui::Color32::from_rgba_unmultiplied(80, 160, 240, 30),
                    );
                    ui.painter().rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.5, egui::Color32::from_rgb(80, 160, 240)),
                        egui::StrokeKind::Inside,
                    );
                }
            });
    }

    if let Some(dragged) = ui_state.dragged_entity.entity {
        if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
            let (drag_name, drag_icon) = match queries.explorer_query.get(dragged) {
                Ok((
                    _,
                    name,
                    _,
                    _,
                    _brick_opt,
                    s_opt,
                    l_opt,
                    m_opt,
                    image_opt,
                    texture_opt,
                    mesh_opt,
                    sound_opt,
                )) => {
                    let icon = if image_opt.is_some() {
                        image_tex
                    } else if texture_opt.is_some() {
                        texture_tex
                    } else if mesh_opt.is_some() {
                        mesh_tex
                    } else if sound_opt.is_some() {
                        sound_tex
                    } else if s_opt.is_some() {
                        script_tex
                    } else if l_opt.is_some() {
                        localscript_tex
                    } else if m_opt.is_some() {
                        modulescript_tex
                    } else {
                        brick_tex
                    };
                    (name.as_str().to_string(), icon)
                }
                Err(_) => ("Item".to_string(), brick_tex),
            };
            egui::Area::new(egui::Id::new("hierarchy_drag_ghost"))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .fixed_pos(pos + egui::vec2(14.0, 10.0))
                .show(ctx, |ui| {
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 235))
                        .stroke(egui::Stroke::new(
                            1.0,
                            egui::Color32::from_rgb(153, 209, 255),
                        ))
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
                                ui.add(egui::Image::new((drag_icon, egui::vec2(16.0, 16.0))));
                                ui.label(
                                    egui::RichText::new(&drag_name)
                                        .size(13.0)
                                        .color(egui::Color32::from_rgb(40, 40, 40)),
                                );
                            });
                        });
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::line_numbers;

    #[test]
    fn reuses_line_numbers_for_the_same_count() {
        let mut cache = None;
        let first_ptr = line_numbers(&mut cache, 12).as_ptr();
        let second_ptr = line_numbers(&mut cache, 12).as_ptr();

        assert_eq!(first_ptr, second_ptr);
        assert_eq!(
            cache.as_ref().unwrap().1,
            " 1\n 2\n 3\n 4\n 5\n 6\n 7\n 8\n 9\n10\n11\n12\n"
        );
    }

    #[test]
    fn rebuilds_line_numbers_when_the_count_changes() {
        let mut cache = None;
        line_numbers(&mut cache, 2);
        let text = line_numbers(&mut cache, 3);

        assert_eq!(text, "1\n2\n3\n");
        assert_eq!(cache.as_ref().unwrap().0, 3);
    }
}
