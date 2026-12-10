use super::history::*;
use super::services::*;
use super::state::*;
use crate::common::game::bricks::components::Brick;
use crate::common::game::bricks::data::{BrickData, spawn_from_data};
use crate::studio::gizmos::ToolGizmo;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use bevy::window::{CursorIcon, SystemCursorIcon};
use std::sync::RwLock;

pub fn select_brick(
    mut clicks: MessageReader<Pointer<Click>>,
    bricks: Query<
        Entity,
        Or<(
            With<Brick>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
        )>,
    >,
    sounds: Query<&crate::common::game::assets::components::Sound>,
    billboards: Query<&ChildOf, With<crate::studio::sound_icons::SpatialSoundBillboard>>,
    gizmos: Query<Entity, With<ToolGizmo>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<Selection>,
    mut context_menu: ResMut<CanvasContextMenu>,
    mut contexts: bevy_egui::EguiContexts,
    drag_state: Res<DragState>,
    part_drag_state: Res<PartDragState>,
) {
    if drag_state.active || part_drag_state.active {
        return;
    }
    if let Ok(ctx) = contexts.ctx_mut() {
        if ctx.egui_wants_pointer_input() || ctx.egui_wants_keyboard_input() {
            return;
        }
    }

    for click in clicks.read() {
        let clicked = click.event_target();
        let target = billboards
            .get(clicked)
            .map(|co| co.parent())
            .unwrap_or(clicked);
        if click.button == PointerButton::Primary {
            if let Ok(sound) = sounds.get(target) {
                if !sound.spatial {
                    selection.entity = None;
                    selection.entities.clear();
                    selection.workspace_selected = false;
                    selection.players_selected = false;
                    context_menu.entity = None;
                    context_menu.position = None;
                    continue;
                }
            }
            if bricks.get(target).is_ok() {
                let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
                if shift {
                    if selection.entities.contains(&target) {
                        selection.entities.retain(|e| *e != target);
                    } else {
                        selection.entities.push(target);
                    }
                    selection.entity = if selection.entities.is_empty() {
                        None
                    } else {
                        Some(selection.entities[0])
                    };
                } else if !selection.entities.contains(&target) {
                    selection.entity = Some(target);
                    selection.entities = vec![target];
                } else {
                    selection.entity = Some(target);
                }
                selection.workspace_selected = false;
                selection.players_selected = false;
                context_menu.entity = None;
                context_menu.position = None;
            } else if gizmos.get(target).is_err() {
                selection.entity = None;
                selection.entities.clear();
                selection.workspace_selected = false;
                selection.players_selected = false;
                context_menu.entity = None;
                context_menu.position = None;
            }
        }
    }
}

pub(crate) fn duplicate_selection(
    commands: &mut Commands,
    selection: &mut Selection,
    history: &mut UndoRedoHistory,
    entities_query: &Query<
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
    studs_query: &Query<&crate::common::game::bricks::components::BrickStuds>,
    brick_colors: &Query<&mut crate::common::game::bricks::components::BrickColor>,
    brick_materials: &Query<&crate::common::game::bricks::components::BrickMaterial>,
    mesh_assets: &Query<&crate::common::game::assets::components::Mesh>,
    sound_assets: &Query<&crate::common::game::assets::components::Sound>,
    texture_assets: &Query<&crate::common::game::assets::components::Texture>,
    spawn_locations: &Query<&crate::common::game::bricks::components::SpawnLocation>,
) {
    let to_duplicate: Vec<Entity> = selection.entities.clone();
    if to_duplicate.is_empty() {
        return;
    }
    let mut new_entities = Vec::new();
    let mut undo_commands = Vec::new();
    for entity in to_duplicate {
        if let Some(mut data) = crate::common::game::bricks::data::capture_brick_data(
            entity,
            entities_query,
            studs_query,
            brick_colors,
            brick_materials,
            mesh_assets,
            sound_assets,
            texture_assets,
            spawn_locations,
        ) {
            let new_entity = crate::common::game::bricks::data::spawn_from_data(commands, &data);
            undo_commands.push(UndoCommand::Spawn {
                entity: new_entity,
                data,
            });
            new_entities.push(new_entity);
        }
    }
    history.push_commands(undo_commands);
    if !new_entities.is_empty() {
        selection.entities = new_entities.clone();
        selection.entity = Some(new_entities[0]);
        selection.workspace_selected = false;
        selection.players_selected = false;
        selection.lighting_selected = false;
    }
}

pub(crate) fn focus_camera_on_selection(
    selection: &Selection,
    bricks: &Query<&GlobalTransform, With<Brick>>,
    camera_query: &mut Query<
        (
            &mut Transform,
            &mut bevy::camera_controller::free_camera::FreeCameraState,
        ),
        With<Camera3d>,
    >,
) {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    let mut count = 0usize;
    for &entity in &selection.entities {
        if let Ok(gt) = bricks.get(entity) {
            let t = gt.translation();
            min = min.min(t);
            max = max.max(t);
            count += 1;
        }
    }
    if count == 0 {
        return;
    }
    let center = (min + max) * 0.5;
    let radius = (max - min).length().max(2.0);
    for (mut transform, mut state) in camera_query.iter_mut() {
        let dir = transform.forward();
        transform.translation = center - dir * (radius * 2.5 + 8.0);
        transform.look_at(center, Vec3::Y);
        let (yaw, pitch, _roll) = transform.rotation.to_euler(bevy::math::EulerRot::YXZ);
        state.pitch = pitch;
        state.yaw = yaw;
    }
}

pub fn handle_delete_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<Selection>,
    mut commands: Commands,
    mut history: ResMut<UndoRedoHistory>,
    mut contexts: bevy_egui::EguiContexts,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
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
    studs_query: Query<&crate::common::game::bricks::components::BrickStuds>,
    brick_colors: Query<&mut crate::common::game::bricks::components::BrickColor>,
    brick_materials: Query<&crate::common::game::bricks::components::BrickMaterial>,
    mesh_assets: Query<&crate::common::game::assets::components::Mesh>,
    sound_assets: Query<&crate::common::game::assets::components::Sound>,
    texture_assets: Query<&crate::common::game::assets::components::Texture>,
    spawn_locations: Query<&crate::common::game::bricks::components::SpawnLocation>,
) {
    if !keys.just_pressed(KeyCode::Delete) && !keys.just_pressed(KeyCode::Backspace) {
        return;
    }
    if *physics_state == crate::common::game::physics::PhysicsSimulationState::Running {
        return;
    }
    if playtest.map_or(false, |p| p.active) {
        return;
    }
    if let Ok(ctx) = contexts.ctx_mut() {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
    }
    if selection.entities.is_empty() {
        return;
    }

    let undo = crate::studio::tools::delete_with_texture_children(
        &mut commands,
        selection.entities.drain(..),
        |entity| crate::common::game::bricks::data::capture_brick_data(
            entity,
            &entities_query,
            &studs_query,
            &brick_colors,
            &brick_materials,
            &mesh_assets,
            &sound_assets,
            &texture_assets,
            &spawn_locations,
        ),
    );
    history.push_commands(undo);
    selection.entity = None;
    selection.workspace_selected = false;
    selection.players_selected = false;
    selection.lighting_selected = false;
}

pub fn handle_hover(
    mut overs: MessageReader<Pointer<Over>>,
    mut outs: MessageReader<Pointer<Out>>,
    gizmos: Query<&ToolGizmo>,
    mut hover_state: ResMut<HoverState>,
) {
    for over in overs.read() {
        let target = over.event_target();
        if gizmos.get(target).is_ok() {
            hover_state.hovered_gizmo = Some(target);
        }
    }
    for out in outs.read() {
        let target = out.event_target();
        if Some(target) == hover_state.hovered_gizmo {
            hover_state.hovered_gizmo = None;
        }
    }
}

pub fn update_cursor(
    mut commands: Commands,
    drag_state: Res<DragState>,
    part_drag_state: Res<PartDragState>,
    mut hover_state: ResMut<HoverState>,
    gizmos: Query<Entity, With<ToolGizmo>>,
    windows: Query<Entity, With<Window>>,
) {
    let Ok(window_entity) = windows.single() else {
        return;
    };
    if let Some(hovered) = hover_state.hovered_gizmo {
        if !gizmos.contains(hovered) {
            hover_state.hovered_gizmo = None;
        }
    }
    if drag_state.active || part_drag_state.active {
        commands
            .entity(window_entity)
            .insert(CursorIcon::from(SystemCursorIcon::Grabbing));
    } else if hover_state.hovered_gizmo.is_some() {
        commands
            .entity(window_entity)
            .insert(CursorIcon::from(SystemCursorIcon::Grab));
    } else {
        commands.entity(window_entity).remove::<CursorIcon>();
    }
}

pub fn handle_marquee_selection(
    mut presses: MessageReader<Pointer<Press>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    hover_state: Res<HoverState>,
    drag_state: Res<DragState>,
    part_drag_state: Res<PartDragState>,
    mut marquee_state: ResMut<MarqueeState>,
    mut selection: ResMut<Selection>,
    camera_query: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    bricks_query: Query<(Entity, &GlobalTransform), With<Brick>>,
    sounds_query: Query<(Entity, &GlobalTransform, &crate::common::game::assets::components::Sound), (With<crate::common::game::assets::components::Sound>, Without<Brick>)>,
    gizmos_query: Query<Entity, With<ToolGizmo>>,
    pickable_parts: Query<
        Entity,
        Or<(
            With<Brick>,
            With<crate::common::game::assets::components::Image>,
            With<crate::common::game::assets::components::Mesh>,
            With<crate::common::game::assets::components::Sound>,
            With<crate::studio::sound_icons::SpatialSoundBillboard>,
        )>,
    >,
    mut contexts: bevy_egui::EguiContexts,
) {
    let pressed_on_object = presses.read().any(|press| {
        press.button == PointerButton::Primary
            && (pickable_parts.contains(press.event_target())
                || gizmos_query.contains(press.event_target()))
    });
    if pressed_on_object {
        marquee_state.active = false;
        marquee_state.start_pos = None;
        marquee_state.current_pos = None;
        return;
    }

    if drag_state.active || part_drag_state.active {
        marquee_state.active = false;
        marquee_state.start_pos = None;
        marquee_state.current_pos = None;
        return;
    }

    let Ok(window) = windows.single() else { return };

    let pointer_over_egui = contexts
        .ctx_mut()
        .is_ok_and(|ctx| ctx.is_pointer_over_egui());

    if mouse_buttons.just_pressed(MouseButton::Left)
        && !hover_state.is_hovering_ui
        && !pointer_over_egui
        && !drag_state.active
        && !part_drag_state.active
    {
        if hover_state.hovered_gizmo.is_some() {
            marquee_state.active = false;
            marquee_state.start_pos = None;
            marquee_state.current_pos = None;
        } else if let Some(cursor_pos) = window.cursor_position() {
            marquee_state.start_pos = Some(cursor_pos);
            marquee_state.current_pos = Some(cursor_pos);
            marquee_state.active = false;
        }
    }

    if mouse_buttons.pressed(MouseButton::Left) {
        if let Some(start) = marquee_state.start_pos {
            if !marquee_state.active && hover_state.hovered_gizmo.is_some() {
                marquee_state.start_pos = None;
                marquee_state.current_pos = None;
                return;
            }
            if let Some(cursor_pos) = window.cursor_position() {
                marquee_state.current_pos = Some(cursor_pos);
                if !marquee_state.active {
                    if start.distance(cursor_pos) > 5.0 {
                        if !drag_state.active && !part_drag_state.active {
                            marquee_state.active = true;
                        }
                    }
                }
            }
        }
    } else if mouse_buttons.just_released(MouseButton::Left) {
        if marquee_state.active {
            if let (Some(start), Some(end)) = (marquee_state.start_pos, marquee_state.current_pos) {
                let min_x = start.x.min(end.x);
                let max_x = start.x.max(end.x);
                let min_y = start.y.min(end.y);
                let max_y = start.y.max(end.y);

                let Some((camera, camera_transform)) = camera_query.iter().next() else {
                    return;
                };

                let mut selected_entities = Vec::new();
                for (entity, global_transform) in &bricks_query {
                    let world_pos = global_transform.translation();
                    if let Ok(screen_pos) = camera.world_to_viewport(camera_transform, world_pos) {
                        if screen_pos.x >= min_x
                            && screen_pos.x <= max_x
                            && screen_pos.y >= min_y
                            && screen_pos.y <= max_y
                        {
                            selected_entities.push(entity);
                        }
                    }
                }
                for (entity, global_transform, sound) in &sounds_query {
                    if !sound.spatial {
                        continue;
                    }
                    let world_pos = global_transform.translation();
                    if let Ok(screen_pos) = camera.world_to_viewport(camera_transform, world_pos) {
                        if screen_pos.x >= min_x
                            && screen_pos.x <= max_x
                            && screen_pos.y >= min_y
                            && screen_pos.y <= max_y
                        {
                            selected_entities.push(entity);
                        }
                    }
                }

                if !selected_entities.is_empty() {
                    selection.entities = selected_entities.clone();
                    selection.entity = Some(selected_entities[0]);
                    selection.workspace_selected = false;
                    selection.players_selected = false;
                    selection.lighting_selected = false;
                } else {
                    selection.entities.clear();
                    selection.entity = None;
                }
            }
        }
        marquee_state.active = false;
        marquee_state.start_pos = None;
        marquee_state.current_pos = None;
    }
}
