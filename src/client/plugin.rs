#[cfg(feature = "bench")]
use super::bench::*;
use super::bricks::*;
use super::components::*;
use super::debug::*;
use super::interpolation::*;
use super::mode::*;
use super::nametag::*;
use super::network::*;
use super::playtest::*;
use super::prediction::*;
use super::state::*;
use super::visuals::*;
use crate::common::game::bricks::components::{Brick, BrickShapeComponent, BrickStuds};
use crate::common::game::bricks::studs;
use crate::common::game::bricks::studs::{StudsAssets, StudsExtension};
use crate::common::game::physics::PhysicsSimulationState;
use crate::common::net::components::NetworkTransform;
use avian3d::prelude::*;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::change_detection::Ref;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use lightyear::prelude::*;

pub struct ClientPlugin;

impl Plugin for ClientPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<bevy_egui::EguiPlugin>() {
            app.add_plugins(bevy_egui::EguiPlugin::default());
        }

        if std::env::var("VERTIGO_RENDER_DIAG")
            .is_ok_and(|value| !value.is_empty() && value != "0")
        {
            if !app.is_plugin_added::<bevy::render::diagnostic::RenderDiagnosticsPlugin>() {
                app.add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin);
            }
            if !app.is_plugin_added::<bevy::diagnostic::LogDiagnosticsPlugin>() {
                app.add_plugins(bevy::diagnostic::LogDiagnosticsPlugin::default());
            }
        }
        if crate::common::game::bricks::material::studs_shader_disabled_by_env() {
            bevy::log::warn!("VERTIGO_NO_STUDS active: bricks render with plain materials");
        }
        if crate::common::game::bricks::material::simple_studs_by_env() {
            bevy::log::warn!("VERTIGO_SIMPLE_STUDS active: stud surface styles forced to block style");
        }
        if crate::common::core::performance::indirect_drawing_disabled_by_env() {
            bevy::log::warn!("VERTIGO_NO_INDIRECT active: cameras use direct drawing");
        }

        app.init_resource::<crate::client::ui::ChatboxState>()
            .add_message::<LeaveGame>()
            .init_resource::<crate::client::ui::chat_container::ChatContState>()
            .init_resource::<crate::client::ui::chat_container::ChatPanelState>()
            .init_resource::<crate::client::ui::chat_container::LocalUsername>()
            .init_resource::<crate::client::ui::ScoreboardPanelState>()
            .init_resource::<crate::client::ui::MainMenuState>()
            .init_resource::<super::detectors::DetectorCursor>()
            .init_resource::<crate::client::ui::MenuHeadshots>()
            .init_resource::<PlaytestState>()
            .init_resource::<StudioPlaytestPhysicsState>()
            .init_resource::<LocalPredictionState>()
            .init_resource::<ReplicationStats>()
            .init_resource::<crate::client::avatar::ClientAvatarStore>()
            .init_resource::<crate::client::avatar::AvatarDownloadPool>()
            .add_plugins(crate::client::player::PlayerPlugin)
            .add_plugins(crate::client::sky::SkyPlugin)
            .add_plugins(crate::common::net::ProtocolPlugin)
            .add_systems(Startup, (setup_physics_initializer, setup_player_assets))
            .add_systems(
                PreUpdate,
                (
                    initialize_client_physics,
                    sync_studio_playtest_physics,
                    crate::client::sky::lighting::apply_server_lighting
                        .after(ReplicationSystems::Receive),
                    crate::client::player::life::apply_player_life
                        .after(ReplicationSystems::Receive)
                        .run_if(is_playtesting),
                ),
            )
            .add_systems(
                FixedFirst,
                restore_local_player_transform.run_if(is_playtesting),
            )
            .add_systems(
                FixedPostUpdate,
                (apply_local_player_teleport, predict_local_player_transform, apply_local_player_movement)
                    .chain()
                    .in_set(PhysicsSystems::Prepare)
                    .after(avian3d::physics_transform::PhysicsTransformSystems::TransformToPosition)
                    .run_if(is_playtesting),
            )
            .add_systems(
                Update,
                (
                    sync_network_transforms_to_client,
                    update_replication_stats,
                    sync_predicted_interpolated_transforms,
                    interpolate_remote_transforms.after(sync_predicted_interpolated_transforms),
                    send_player_moves,
                    sync_local_player,
                    sync_local_player_properties.after(sync_local_player),
                    attach_character_visuals.after(sync_local_player),
                    (
                        crate::client::avatar::request_missing.after(attach_character_visuals),
                        crate::client::avatar::handle_urls
                            .after(crate::client::avatar::request_missing),
                        crate::client::avatar::poll_downloads
                            .after(crate::client::avatar::handle_urls),
                        crate::client::avatar::apply_look
                            .after(crate::client::avatar::poll_downloads),
                    ),
                    update_local_player_transparency,
                    hide_confirmed_player_visuals.after(update_local_player_transparency),
                    update_avatar_visual_lod,
                    send_hello_message,
                    handle_kick_message,
                    handle_auth_success,
                    handle_chat_broadcast,
                    crate::client::hat_drop::drop_hats_on_equal.after(crate::client::avatar::apply_look),
                )
                    .run_if(is_playtesting),
            )
            .add_systems(
                Update,
                (
                    crate::client::ui::fetch_menu_headshots,
                    crate::client::ui::apply_menu_headshots,
                )
                    .run_if(is_playtesting),
            )
            .add_systems(Update, cleanup_orphaned_visuals)
            .add_systems(Update, (reset_playtest_transient_state, crate::client::avatar::reset_on_exit))
            .add_systems(Update, crate::client::ui::toggle_main_menu.run_if(is_playtesting))
            .add_systems(
                PostUpdate,
                leave_client
                    .before(ConnectionSystems::Send)
                    .run_if(|| app_mode() == "client"),
            )
            .init_resource::<crate::scripting::userdata::mouse::CursorRay>()
            .init_resource::<super::tool_scripts::PendingToolActivation>()
            .add_systems(
                PostUpdate,
                (
                    super::detectors::sample_mouse_ray,
                    super::tool_scripts::dispatch_activation,
                ).chain()
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(bevy_egui::EguiPostUpdateSet::ProcessOutput),
            )
            .add_systems(
                PostUpdate,
                super::detectors::update_detectors
                    .before(super::player::play_camera::update_camera)
                    .before(crate::client::cursor::apply_client_cursor),
            )
            .add_systems(
                PostUpdate,
                crate::client::cursor::apply_client_cursor
                    .after(bevy_egui::EguiPostUpdateSet::ProcessOutput),
            );
        #[cfg(debug_assertions)]
        app.add_systems(
            Update,
            (debug_cameras, debug_players).run_if(is_playtesting),
        );
        #[cfg(debug_assertions)]
        {
            use bevy::diagnostic::{
                FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin,
                SystemInformationDiagnosticsPlugin,
            };
            use bevy::dev_tools::fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin};
            if !app.is_plugin_added::<FrameTimeDiagnosticsPlugin>() {
                app.add_plugins(FrameTimeDiagnosticsPlugin::default());
            }
            if !app.is_plugin_added::<SystemInformationDiagnosticsPlugin>() {
                app.add_plugins(SystemInformationDiagnosticsPlugin);
            }
            if !app.is_plugin_added::<LogDiagnosticsPlugin>() {
                app.add_plugins(LogDiagnosticsPlugin::default());
            }
            if std::env::var("VERTIGO_DIAG")
                .is_ok_and(|value| !value.is_empty() && value != "0")
                && !app.is_plugin_added::<FpsOverlayPlugin>()
            {
                app.add_plugins(FpsOverlayPlugin {
                    config: FpsOverlayConfig {
                        frame_time_graph_config:
                            bevy::dev_tools::fps_overlay::FrameTimeGraphConfig::target_fps(60.0),
                        ..default()
                    },
                });
            }
        }
        app.add_systems(
            bevy_egui::EguiPrimaryContextPass,
            (
                crate::client::ui::configure_client_visuals,
                crate::client::ui::draw_scoreboard,
                crate::client::ui::draw_chatbox,
                crate::client::ui::tool_hotbar::draw_tool_hud
                    .after(crate::client::ui::draw_chat_container)
                    .after(crate::client::ui::draw_main_menu),
                crate::client::ui::draw_chat_container,
                crate::client::ui::draw_main_menu.after(crate::client::ui::draw_chatbox),
                crate::client::ui::draw_shift_lock_cursor.after(crate::client::ui::draw_main_menu),
                draw_nametags,
            )
                .run_if(is_playtesting),
        )
        .add_observer(on_client_connected)
        .add_observer(on_player_added)
        .add_observer(on_player_removed)
        .add_observer(on_brick_added)
        .add_observer(on_network_transform_added);
    }
}
