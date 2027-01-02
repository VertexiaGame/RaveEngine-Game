pub mod auth;
pub mod avatar_display;
pub mod camera;
pub mod discord;
pub mod edit;
pub mod gizmos;
pub mod picking;
pub mod publish;
pub mod sound_icons;
mod tool_preview;
pub mod tools;
pub mod ui;

use bevy::camera_controller::free_camera::FreeCameraPlugin;
use bevy::prelude::*;
use bevy_egui::EguiPrimaryContextPass;

pub const APP_NAME: &str = "VERTEXIA Studio";

pub struct StudioPlugin;

impl Plugin for StudioPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<bevy_egui::EguiPlugin>() {
            app.add_plugins(bevy_egui::EguiPlugin::default());
        }
        if !app.is_plugin_added::<bevy::diagnostic::FrameTimeDiagnosticsPlugin>() {
            app.add_plugins(bevy::diagnostic::FrameTimeDiagnosticsPlugin::default());
        }
        #[cfg(debug_assertions)]
        {
            use bevy::diagnostic::{
                LogDiagnosticsPlugin, SystemInformationDiagnosticsPlugin,
            };
            use bevy::dev_tools::fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin};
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
        if !app.is_plugin_added::<bevy::render::occlusion_culling::OcclusionCullingPlugin>() {
            app.add_plugins(bevy::render::occlusion_culling::OcclusionCullingPlugin);
        }
        app.init_resource::<auth::StudioAuthStore>()
            .init_resource::<auth::StudioAuthFlow>()
            .init_resource::<discord::DiscordPresence>()
            .init_resource::<avatar_display::AvatarUi>()
            .add_systems(FixedFirst, limit_preview_physics_catch_up)
            .add_systems(Startup, (auth::init_studio_auth, edit::init_edit_studio_target).chain())
            .add_systems(Startup, ui::tool_objects::setup_starter_pack)
            .add_systems(
                PreUpdate,
                crate::studio::camera::disable_camera_on_ui_interaction
                    .after(bevy_egui::EguiPreUpdateSet::BeginPass)
                    .before(bevy::picking::PickingSystems::ProcessInput),
            )
            .add_systems(
                Update,
                (
                    auth::poll_studio_auth_flow,
                    discord::tick_discord_presence,
                    avatar_display::poll_auth,
                    avatar_display::apply_image,
                    avatar_display::sync_name,
                ),
            )
            .add_systems(
                Update,
                (
                    edit::auto_login_for_edit,
                    edit::kick_off_edit_download,
                    edit::poll_edit_download,
                )
                    .chain(),
            )
            .init_state::<tools::ToolState>()
            .init_state::<tools::OnboardingState>()
            .init_resource::<tools::Selection>()
            .init_resource::<tools::DragState>()
            .init_resource::<tools::PartDragState>()
            .init_resource::<tools::HoverState>()
            .init_resource::<tools::CanvasContextMenu>()
            .init_resource::<tools::MarqueeState>()
            .init_resource::<ui::StudioUiTextureIds>()
            .init_resource::<ui::EditorViewport>()
            .init_resource::<ui::CameraSpeedIndicator>()
            .init_resource::<ui::FovIndicator>()
            .init_resource::<ui::CopiedEntityBuffer>()
            .init_resource::<ui::HierarchyDraggedEntity>()
            .init_resource::<ui::SettingsWindow>()
            .init_resource::<ui::VrtxSaveSettings>()
            .init_resource::<ui::StudioSettings>()
            .init_resource::<ui::resources::ActiveScriptEditor>()
            .init_resource::<ui::resources::PlayInClientProcesses>()
            .init_resource::<ui::resources::PlaytestBackup>()
            .init_resource::<ui::resources::FileDialogState>()
            .init_resource::<edit::OpenWebsiteWindow>()
            .init_resource::<ui::panels::output::OutputPanelState>()
            .init_resource::<tools::SnapConfig>()
            .init_resource::<tools::UndoRedoHistory>()
            .init_resource::<tools::PlayersService>()
            .init_resource::<sound_icons::SpatialSoundIconCache>()
            .init_resource::<sound_icons::StudioShowAudio>()
            .init_resource::<ui::panels::onboarding::OnboardingData>()
            .init_resource::<publish::PublishWindow>()
            .add_message::<tools::UndoRedoAction>()
            .add_message::<tools::StudioEditAction>()
            .insert_resource(bevy::picking::mesh_picking::MeshPickingSettings {
                require_markers: false,
                ray_cast_visibility:
                    bevy::picking::mesh_picking::ray_cast::RayCastVisibility::Visible,
            })
            .add_plugins(picking::GatedMeshPickingPlugin)
            .add_plugins(FreeCameraPlugin)
            .add_systems(
                Startup,
                (
                    crate::studio::camera::setup_studio
                        .after(crate::common::game::bricks::studs::setup_studs),
                    ui::setup_ui_assets,
                ),
            )
            .add_systems(
                Update,
                (
                    (
                        tools::handle_hover,
                        tools::select_brick,
                        tools::handle_drag_start,
                        tools::handle_part_drag_start,
                        tools::handle_keyboard_shortcuts,
                        tools::handle_drag,
                        tools::handle_part_drag,
                        tools::handle_drag_end,
                        tools::handle_part_drag_end,
                        tools::handle_marquee_selection,
                        tools::handle_studio_edit_actions,
                        tools::handle_undo_redo_action,
                        gizmos::update_gizmos,
                    ).chain(),
                    tools::update_cursor,
                    sound_icons::ensure_spatial_sound_icons,
                    sound_icons::update_spatial_sound_billboards,
                    sound_icons::update_spatial_sound_visibility,
                    sound_icons::draw_spatial_sound_ranges,
                )
                    .run_if(in_state(tools::OnboardingState::Inactive)),
            )
            .add_systems(
                Update,
                (ui::updatecameraspeedindicator, ui::update_camera_fov),
            )
            .add_systems(
                Update,
                (
                    crate::studio::camera::sync_gizmo_camera
                        .after(crate::studio::camera::apply_studio_camera_settings),
                    crate::studio::camera::disable_cameras_on_minimization,
                    crate::studio::camera::apply_studio_camera_settings,
                    ui::resources::handle_file_dialog_results,
                ),
            )
            .add_systems(Update, ui::resources::cleanup_play_processes_on_exit)
            .add_systems(
                PostUpdate,
                tool_preview::sync_tool_preview
                    .after(bevy_egui::EguiPostUpdateSet::EndPass)
                    .before(bevy::transform::TransformSystems::Propagate),
            )
            .add_systems(
                PostUpdate,
                camera::sync_editor_viewport
                    .after(bevy_egui::EguiPostUpdateSet::EndPass)
                    .before(bevy::camera::CameraUpdateSystems),
            )
            .add_systems(
                PostUpdate,
                tools::correct_child_transforms
                    .run_if(tools::any_brick_transform_changed)
                    .after(bevy::transform::TransformSystems::Propagate)
                    .before(crate::common::game::bricks::optimize_brick_visibility),
            )
            .add_systems(
                PostUpdate,
                gizmos::sync_gizmos
                    .after(bevy::transform::TransformSystems::Propagate)
                    .after(tools::correct_child_transforms)
                    .before(bevy::camera::visibility::VisibilitySystems::CheckVisibility)
                    .run_if(in_state(tools::OnboardingState::Inactive)),
            )
            .add_systems(
                PostUpdate,
                gizmos::draw_selection_outline
                    .after(tools::correct_child_transforms)
                    .after(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate)
                    .run_if(in_state(tools::OnboardingState::Inactive)),
            )
            .add_observer(ui::resources::start_playtest_client_scripts)
            .add_observer(ui::resources::stop_playtest_client_scripts)
            .add_systems(
                EguiPrimaryContextPass,
                ui::studio_ui.after(crate::client::ui::draw_main_menu),
            );
    }
}

fn limit_preview_physics_catch_up(
    state: Res<crate::common::game::physics::PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    mut time: ResMut<Time<Fixed>>,
) {
    use crate::common::game::physics::PhysicsSimulationState;

    if *state != PhysicsSimulationState::Running || playtest.is_some_and(|state| state.active) {
        return;
    }

    let timestep = time.timestep();
    let overstep = time.overstep();
    let pending = overstep.as_nanos() / timestep.as_nanos();
    if pending > 1 {
        time.discard_overstep(timestep * (pending as u32 - 1));
    }
}

#[cfg(test)]
#[test]
fn local_preview_limits_fixed_ticks_during_a_frame_stall() {
    use crate::client::PlaytestState;
    use crate::common::game::physics::PhysicsSimulationState;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct Ticks(u32);

    let mut app = App::new();
    app.add_plugins(MinimalPlugins)
        .insert_resource(PhysicsSimulationState::Running)
        .init_resource::<PlaytestState>()
        .init_resource::<Ticks>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
        .add_systems(FixedFirst, limit_preview_physics_catch_up)
        .add_systems(FixedUpdate, |mut ticks: ResMut<Ticks>| ticks.0 += 1);
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Ticks>().0, 2);
    assert_eq!(app.world().resource::<Time<Fixed>>().overstep(), Duration::from_micros(6250));

    app.world_mut().resource_mut::<PlaytestState>().active = true;
    app.world_mut().resource_mut::<Ticks>().0 = 0;
    app.update();
    assert_eq!(app.world().resource::<Ticks>().0, 6);
}

#[cfg(feature = "bench")]
fn spawn_studio_benchmark(mut commands: Commands) {
    let target = commands
        .spawn((
            Name::new("BenchBrick"),
            Transform::default(),
            GlobalTransform::default(),
            crate::common::game::bricks::components::Brick,
        ))
        .id();
    commands.insert_resource(tools::Selection {
        entity: Some(target),
        entities: vec![target],
        ..default()
    });
}

#[cfg(feature = "bench")]
fn update_studio_benchmark(
    state: Res<State<tools::ToolState>>,
    mut next_state: ResMut<NextState<tools::ToolState>>,
    mut frame: Local<usize>,
    mut line_cache: Local<Option<(usize, String)>>,
) {
    *frame += 1;
    let next = match state.get() {
        tools::ToolState::Move => tools::ToolState::Size,
        tools::ToolState::Size => tools::ToolState::Rotate,
        _ => tools::ToolState::Move,
    };
    next_state.set(next);
    ui::line_numbers(&mut line_cache, 100 + (*frame % 2));
}

#[cfg(feature = "bench")]
fn record_studio_assets(
    meshes: Res<Assets<Mesh>>,
    materials: Res<Assets<StandardMaterial>>,
    mut stats: ResMut<crate::common::core::bench::BenchStats>,
) {
    stats.set_asset_counts(meshes.len(), materials.len());
}

#[cfg(feature = "bench")]
pub fn add_studio_benchmark(app: &mut App) {
    app.init_state::<tools::ToolState>()
        .init_resource::<tools::Selection>()
        .init_asset::<StandardMaterial>()
        .add_systems(Startup, spawn_studio_benchmark)
        .add_systems(
            Update,
            (update_studio_benchmark, gizmos::update_gizmos).chain(),
        )
        .add_systems(
            Last,
            record_studio_assets.before(crate::common::core::bench::bench_finish_frame),
        );
}
