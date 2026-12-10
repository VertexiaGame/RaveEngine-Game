use super::history::*;
use super::selection::*;
use super::services::*;
use super::state::*;
use crate::common::game::bricks::components::Brick;
use crate::common::game::bricks::data::{BrickData, spawn_from_data};
use crate::studio::gizmos::ToolGizmo;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use bevy::window::{CursorIcon, SystemCursorIcon};
use std::sync::RwLock;

pub fn handle_keyboard_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut action_writer: MessageWriter<UndoRedoAction>,
    mut next_tool: ResMut<NextState<ToolState>>,
    current_tool: Res<State<ToolState>>,
    mut selection: ResMut<Selection>,
    mut commands: Commands,
    mut history: ResMut<UndoRedoHistory>,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    mut contexts: bevy_egui::EguiContexts,
    entities_query: Query<
        (
            Entity,
            &mut Transform,
            &Name,
            Option<&ChildOf>,
            Option<&Children>,
            Option<&Brick>,
            Option<&mut crate::common::game::bricks::components::BrickShapeComponent>,
            &GlobalTransform,
            Option<&Mesh3d>,
            Option<
                &MeshMaterial3d<
                    bevy::pbr::ExtendedMaterial<
                        StandardMaterial,
                        crate::common::game::bricks::studs::ShadowOpacityExtension,
                    >,
                >,
            >,
            Option<
                &MeshMaterial3d<
                    bevy::pbr::ExtendedMaterial<
                        StandardMaterial,
                        crate::common::game::bricks::studs::StudsExtension,
                    >,
                >,
            >,
            Option<&mut crate::common::game::bricks::components::BrickPhysics>,
        ),
        Without<Camera3d>,
    >,

    data_queries: (
        Query<&crate::common::game::bricks::components::BrickStuds>,
        Query<&mut crate::common::game::bricks::components::BrickColor>,
        Query<&crate::common::game::bricks::components::BrickMaterial>,
        Query<&crate::common::game::assets::components::Mesh>,
        Query<&crate::common::game::assets::components::Sound>,
        Query<&crate::common::game::assets::components::Texture>,
        Query<&crate::common::game::bricks::components::SpawnLocation>,
    ),
    mut camera_query: Query<
        (
            &mut Transform,
            &mut bevy::camera_controller::free_camera::FreeCameraState,
        ),
        With<Camera3d>,
    >,
    bricks_global: Query<&GlobalTransform, With<Brick>>,
) {
    let (studs_query, brick_colors, brick_materials, mesh_assets, sound_assets, texture_assets, spawn_locations) = data_queries;
    let Ok(ctx) = contexts.ctx_mut() else { return };
    if ctx.egui_wants_keyboard_input() {
        return;
    }

    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);

    if ctrl {
        if keys.just_pressed(KeyCode::KeyZ) {
            if shift {
                action_writer.write(UndoRedoAction::Redo);
            } else {
                action_writer.write(UndoRedoAction::Undo);
            }
        } else if keys.just_pressed(KeyCode::KeyY) {
            action_writer.write(UndoRedoAction::Redo);
        } else if keys.just_pressed(KeyCode::KeyD) {
            duplicate_selection(
                &mut commands,
                &mut selection,
                &mut history,
                &entities_query,
                &studs_query,
                &brick_colors,
                &brick_materials,
                &mesh_assets,
                &sound_assets,
                &texture_assets,
                &spawn_locations,
            );
        }
        return;
    }

    if *physics_state == crate::common::game::physics::PhysicsSimulationState::Running {
        return;
    }
    if playtest.map_or(false, |p| p.active) {
        return;
    }
    if mouse_buttons.pressed(MouseButton::Right) {
        return;
    }

    if keys.any_just_pressed([KeyCode::Digit1, KeyCode::Numpad1]) {
        next_tool.set(if *current_tool.get() == ToolState::Move {
            ToolState::None
        } else {
            ToolState::Move
        });
    } else if keys.any_just_pressed([KeyCode::Digit2, KeyCode::Numpad2]) {
        next_tool.set(if *current_tool.get() == ToolState::Rotate {
            ToolState::None
        } else {
            ToolState::Rotate
        });
    } else if keys.any_just_pressed([KeyCode::Digit3, KeyCode::Numpad3]) {
        next_tool.set(if *current_tool.get() == ToolState::Size {
            ToolState::None
        } else {
            ToolState::Size
        });
    } else if keys.just_pressed(KeyCode::KeyF) {
        focus_camera_on_selection(&selection, &bricks_global, &mut camera_query);
    }
}
