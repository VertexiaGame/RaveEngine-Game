use super::{
    ActiveScriptEditor, CameraSpeedIndicator, CopiedEntityBuffer, FileDialogState, FovIndicator,
    GraphicsSettings, HierarchyDraggedEntity, SettingsWindow, StudioSettings, StudioUiAssets,
    StudioUiTextureIds, VrtxSaveSettings, panels,
};
use crate::common::game::bricks::components::Brick;
use crate::studio::tools::{Selection, ToolState};
use bevy::ecs::system::SystemParam;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;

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
    pub edit_actions: MessageWriter<'w, crate::studio::tools::StudioEditAction>,
    pub physics_state: Res<'w, crate::common::game::physics::PhysicsSimulationState>,
    pub physics_action_writer:
        MessageWriter<'w, crate::common::game::physics::PhysicsSimulationAction>,
    pub gravity: Option<ResMut<'w, avian3d::prelude::Gravity>>,
    pub brick_colors:
        Query<'w, 's, &'static mut crate::common::game::bricks::components::BrickColor>,
    pub players_service: Option<ResMut<'w, crate::studio::tools::PlayersService>>,
    pub lighting_config: ResMut<'w, crate::client::sky::LightingConfig>,
    pub workspace_bevels: ResMut<'w, crate::common::game::bricks::components::WorkspaceDisableBevels>,
    pub workspace_studs: ResMut<'w, crate::common::game::bricks::WorkspaceShowStuds>,
    pub show_audio: ResMut<'w, crate::studio::sound_icons::StudioShowAudio>,
    pub asset_status: Res<'w, crate::common::game::assets::status::AssetStatusCache>,
    pub mesh_cache: Res<'w, crate::common::game::assets::MeshAssetCache>,
    pub physics_backups: Query<'w, 's, &'static crate::common::game::physics::TransformBackup>,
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
    pub settings_window: ResMut<'w, SettingsWindow>,
    pub graphics_settings: ResMut<'w, GraphicsSettings>,
    pub vrtx_save_settings: ResMut<'w, VrtxSaveSettings>,
    pub studio_settings: ResMut<'w, StudioSettings>,
    pub onboarding_state: Res<'w, State<crate::studio::tools::OnboardingState>>,
    pub next_onboarding_state: ResMut<'w, NextState<crate::studio::tools::OnboardingState>>,
    pub onboarding_data: ResMut<'w, crate::studio::ui::panels::onboarding::OnboardingData>,
    pub marquee_state: Res<'w, crate::studio::tools::MarqueeState>,
    pub playtest_state: ResMut<'w, crate::client::PlaytestState>,
    pub playtest_backup: ResMut<'w, crate::studio::ui::resources::PlaytestBackup>,
    pub active_editor: ResMut<'w, ActiveScriptEditor>,
    pub file_dialog_state: ResMut<'w, FileDialogState>,
    pub output_panel: ResMut<'w, panels::output::OutputPanelState>,
    pub auth_flow: ResMut<'w, crate::studio::auth::StudioAuthFlow>,
    pub auth_store: ResMut<'w, crate::studio::auth::StudioAuthStore>,
    pub avatar_ui: ResMut<'w, crate::studio::avatar_display::AvatarUi>,
    pub publish_window: ResMut<'w, crate::studio::publish::PublishWindow>,
    pub(crate) open_website: ResMut<'w, crate::studio::edit::OpenWebsiteWindow>,
    pub edit_place: Option<ResMut<'w, crate::studio::edit::EditStudioState>>,
}

#[derive(SystemParam)]
pub struct UiQueries<'w, 's> {
    pub tool_scene: super::tool_objects::ToolScene<'w, 's>,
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
    pub playtest_replicas: Query<'w, 's, Entity, With<lightyear::prelude::Replicated>>,
    pub studs_query: Query<'w, 's, &'static crate::common::game::bricks::components::BrickStuds>,
    pub brick_materials:
        Query<'w, 's, &'static crate::common::game::bricks::components::BrickMaterial>,
    pub mesh_asset_query: Query<'w, 's, &'static crate::common::game::assets::components::Mesh>,
    pub texture_asset_query:
        Query<'w, 's, &'static crate::common::game::assets::components::Texture>,
    pub spawn_locations:
        Query<'w, 's, &'static crate::common::game::bricks::components::SpawnLocation>,
    pub sound_asset_query: Query<'w, 's, &'static crate::common::game::assets::components::Sound>,
    pub explorer_changes: Query<
        'w,
        's,
        (),
        Or<(
            Changed<Name>,
            Changed<ChildOf>,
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
    pub removed_names: RemovedComponents<'w, 's, Name>,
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
