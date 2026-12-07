use super::components::*;
use super::mode::*;
use super::state::*;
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

pub(crate) fn update_studio_playtest_physics(
    active: bool,
    time_physics: &mut Time<Physics>,
    state: &mut PhysicsSimulationState,
    playtest_physics: &mut StudioPlaytestPhysicsState,
) {
    if active {
        if playtest_physics.previous.is_none() {
            playtest_physics.previous = Some((*state, time_physics.is_paused()));
        }
        *state = PhysicsSimulationState::Running;
        time_physics.unpause();
    } else if let Some((previous_state, was_paused)) = playtest_physics.previous.take() {
        *state = previous_state;
        if was_paused {
            time_physics.pause();
        } else {
            time_physics.unpause();
        }
    }
}

pub(crate) fn sync_studio_playtest_physics(
    playtest: Res<PlaytestState>,
    mut time_physics: ResMut<Time<Physics>>,
    mut state: ResMut<PhysicsSimulationState>,
    mut playtest_physics: ResMut<StudioPlaytestPhysicsState>,
) {
    if app_mode() != "studio" {
        return;
    }
    update_studio_playtest_physics(
        playtest.active,
        &mut time_physics,
        &mut state,
        &mut playtest_physics,
    );
}

pub(crate) fn reset_playtest_transient_state(
    playtest: Option<Res<PlaytestState>>,
    mut prediction: ResMut<LocalPredictionState>,
    mut stats: ResMut<ReplicationStats>,
    mut chat: ResMut<crate::client::ui::chat_container::ChatContState>,
    mut chatbox: ResMut<crate::client::ui::ChatboxState>,
    mut local_username: ResMut<crate::client::ui::chat_container::LocalUsername>,
) {
    if is_playtesting(playtest) {
        return;
    }
    if prediction.server_sample.is_some() {
        *prediction = LocalPredictionState::default();
    }
    if stats.last_change.is_some() {
        *stats = ReplicationStats::default();
    }
    if !chat.messages.is_empty() {
        chat.messages.clear();
    }
    if !chatbox.text.is_empty() || chatbox.cooldown_until != 0.0 {
        *chatbox = crate::client::ui::ChatboxState::default();
    }
    if !local_username.0.is_empty() {
        local_username.0.clear();
    }
}

pub(crate) fn setup_physics_initializer(
    mut commands: Commands,
    mut egui_global_settings: ResMut<bevy_egui::EguiGlobalSettings>,
    graphics_settings: Option<Res<crate::common::core::performance::GraphicsSettings>>,
) {
    if app_mode() == "studio" {
        return;
    }

    egui_global_settings.auto_create_primary_context = false;

    commands.spawn(ClientPhysicsInitializer);
    commands.spawn(Name::new("Workspace"));
    commands.insert_resource(crate::scripting::vm::client_vm::ClientScriptVM::new());

    let (startup_msaa, startup_filter) = graphics_settings
        .as_ref()
        .map(|settings| {
            (
                settings.msaa.to_msaa(),
                settings.shadow_filter.method(),
            )
        })
        .unwrap_or((Msaa::Sample4, bevy::light::ShadowFilteringMethod::Gaussian));

    let mut startup_camera = commands.spawn((
        Camera3d::default(),
        Camera::default(),
        StartupCamera,
        Transform::from_xyz(0.0, 15.0, 30.0).looking_at(Vec3::ZERO, Vec3::Y),
        startup_msaa,
        startup_filter,
        bevy_egui::PrimaryEguiContext,
    ));
    if crate::common::core::performance::indirect_drawing_disabled_by_env() {
        startup_camera.insert(bevy::render::view::NoIndirectDrawing);
    }
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            clear_color: ClearColorConfig::None,
            ..default()
        },
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        bevy::ui::prelude::IsDefaultUiCamera,
        startup_msaa,
    ));
}

pub fn setup_player_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(crate::client::player::loader::AvatarBodyAssets::load(
        &mut meshes,
        &mut materials,
    ));
}

pub(crate) fn initialize_client_physics(
    mut time_physics: ResMut<Time<Physics>>,
    mut state: ResMut<PhysicsSimulationState>,
    mut commands: Commands,
    query: Query<Entity, With<ClientPhysicsInitializer>>,
) {
    if query.is_empty() {
        return;
    }
    *state = PhysicsSimulationState::Running;
    time_physics.unpause();
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
