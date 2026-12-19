use super::history::*;
use super::state::*;
use crate::common::game::bricks::components::Brick;
use crate::studio::gizmos::ToolGizmo;
use bevy::camera::primitives::Aabb;
use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraState};
use bevy::prelude::*;
use bevy::window::{CursorIcon, SystemCursorIcon};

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
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<bevy::input::mouse::AccumulatedMouseMotion>,
    mut right_drag_distance: Local<f32>,
    mut selection: ResMut<Selection>,
    mut context_menu: ResMut<CanvasContextMenu>,
    mut contexts: bevy_egui::EguiContexts,
    viewport: Res<crate::studio::ui::EditorViewport>,
    drag_state: Res<DragState>,
    part_drag_state: Res<PartDragState>,
) {
    if mouse_buttons.just_pressed(MouseButton::Right) {
        *right_drag_distance = 0.0;
    } else if mouse_buttons.pressed(MouseButton::Right)
        || mouse_buttons.just_released(MouseButton::Right)
    {
        *right_drag_distance += mouse_motion.delta.length();
    }

    if drag_state.active || part_drag_state.active {
        clicks.clear();
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    if !viewport.allows_pointer(ctx) || ctx.egui_wants_keyboard_input() {
        clicks.clear();
        return;
    }

    let extend = selection_modifier(&keys);
    for click in clicks.read() {
        let clicked = click.event_target();
        let target = billboards
            .get(clicked)
            .map(|co| co.parent())
            .unwrap_or(clicked);
        if click.button == PointerButton::Secondary {
            if *right_drag_distance <= 5.0
                && bricks.contains(target)
                && let Some(pos) = ctx.pointer_interact_pos()
            {
                context_menu.entity = Some(target);
                context_menu.position = Some(Vec2::new(pos.x, pos.y));
                break;
            }
        } else if click.button == PointerButton::Primary {
            if let Ok(sound) = sounds.get(target) {
                if !sound.spatial {
                    if !extend {
                        *selection = Selection::default();
                    }
                    context_menu.entity = None;
                    context_menu.position = None;
                    continue;
                }
            }
            if bricks.get(target).is_ok() {
                if extend {
                    if selection.entities.contains(&target) {
                        selection.entities.retain(|e| *e != target);
                        if selection.entity == Some(target) {
                            selection.entity = selection.entities.first().copied();
                        }
                    } else {
                        selection.entities.push(target);
                        selection.entity = Some(target);
                    }
                } else if !selection.entities.contains(&target) {
                    selection.replace_entities(vec![target]);
                } else {
                    selection.entity = Some(target);
                }
                selection.workspace_selected = false;
                selection.players_selected = false;
                selection.lighting_selected = false;
                context_menu.entity = None;
                context_menu.position = None;
            } else if gizmos.get(target).is_err() && !extend {
                *selection = Selection::default();
                context_menu.entity = None;
                context_menu.position = None;
            }
        }
    }
}

pub(crate) fn selection_modifier(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
    ])
}

pub(crate) fn copy_name(name: &str, names: &mut std::collections::HashSet<String>) -> String {
    let base = format!("{name} - Copy");
    let mut candidate = base.clone();
    let mut index = 2;
    while !names.insert(candidate.clone()) {
        candidate = format!("{base} {index}");
        index += 1;
    }
    candidate
}

pub(crate) fn duplicate_selection(
    commands: &mut Commands,
    selection: &mut Selection,
    history: &mut UndoRedoHistory,
    targets: Vec<Entity>,
    capture: impl Fn(Entity) -> Option<crate::common::game::bricks::data::BrickData>,
    mut names: std::collections::HashSet<String>,
) {
    let originals: Vec<_> = targets
        .into_iter()
        .filter_map(|entity| Some((entity, capture(entity)?)))
        .collect();
    let included_children: bevy::ecs::entity::EntityHashSet = originals
        .iter()
        .flat_map(|(_, data)| data.visual_children.iter().map(|child| child.entity))
        .collect();
    let mut copied_entities = bevy::ecs::entity::EntityHashMap::default();
    let mut copies = Vec::new();
    for (original, mut data) in originals {
        if included_children.contains(&original) {
            continue;
        }
        data.name = copy_name(&data.name, &mut names);
        let parent = data.parent.take();
        let (entity, _) = spawn_tracked(commands, &mut data);
        data.parent = parent;
        copied_entities.insert(original, entity);
        copies.push((entity, data));
    }
    let mut new_entities = Vec::with_capacity(copies.len());
    let mut undo_commands = Vec::with_capacity(copies.len());
    for (entity, mut data) in copies {
        if let Some(parent) = &mut data.parent {
            *parent = copied_entities.get(parent).copied().unwrap_or(*parent);
            if let Ok(mut parent_commands) = commands.get_entity(*parent) {
                parent_commands.add_child(entity);
            }
        }
        undo_commands.push(UndoCommand::Spawn { entity, data });
        new_entities.push(entity);
    }
    history.push_commands(undo_commands);
    if !new_entities.is_empty() {
        selection.replace_entities(new_entities);
    }
}

pub(crate) fn focus_camera_on_selection(
    selection: &Selection,
    targets: &Query<(&GlobalTransform, Option<&Aabb>), Without<FreeCamera>>,
    camera_query: &mut Query<
        (&Camera, &Projection, &mut Transform, &mut FreeCameraState),
        With<Camera3d>,
    >,
) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for &entity in &selection.entities {
        let Ok((global, aabb)) = targets.get(entity) else { continue };
        if let Some(aabb) = aabb {
            let center = Vec3::from(aabb.center);
            let half = Vec3::from(aabb.half_extents);
            for x in [-half.x, half.x] {
                for y in [-half.y, half.y] {
                    for z in [-half.z, half.z] {
                        let corner = global.transform_point(center + Vec3::new(x, y, z));
                        min = min.min(corner);
                        max = max.max(corner);
                    }
                }
            }
        } else {
            min = min.min(global.translation());
            max = max.max(global.translation());
        }
    }
    if !min.is_finite() || !max.is_finite() {
        return;
    }
    let center = (min + max) * 0.5;
    let radius = ((max - min).length() * 0.5).max(0.5);
    for (camera, projection, mut transform, mut state) in camera_query.iter_mut() {
        let Projection::Perspective(perspective) = projection else { continue };
        if !camera.is_active {
            continue;
        }
        let half_vertical = perspective.fov * 0.5;
        let aspect_ratio = camera.logical_viewport_size()
            .filter(|size| size.x > 0.0 && size.y > 0.0)
            .map_or(perspective.aspect_ratio, |size| size.x / size.y);
        let half_horizontal = (half_vertical.tan() * aspect_ratio).atan();
        let half_angle = half_vertical.min(half_horizontal);
        let distance = (radius * 1.15 / half_angle.sin()).max(radius + perspective.near);
        transform.translation = center - transform.forward() * distance;
        let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
        state.yaw = yaw;
        state.pitch = pitch;
        state.velocity = Vec3::ZERO;
        state.rotation_curve = None;
    }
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
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    hover_state: Res<HoverState>,
    drag_state: Res<DragState>,
    part_drag_state: Res<PartDragState>,
    mut marquee_state: ResMut<MarqueeState>,
    mut selection: ResMut<Selection>,
    camera_query: Query<(&Camera, &GlobalTransform), With<FreeCamera>>,
    parts_query: Query<
        (Entity, &GlobalTransform),
        Or<(With<Brick>, With<crate::common::game::assets::components::Mesh>)>,
    >,
    sounds_query: Query<
        (Entity, &GlobalTransform, &crate::common::game::assets::components::Sound),
        (Without<Brick>, Without<crate::common::game::assets::components::Mesh>),
    >,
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
    viewport: Res<crate::studio::ui::EditorViewport>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        *marquee_state = MarqueeState::default();
        return;
    }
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

    let pointer_in_viewport = contexts
        .ctx_mut()
        .is_ok_and(|ctx| viewport.allows_pointer(ctx));

    if mouse_buttons.just_pressed(MouseButton::Left)
        && !hover_state.is_hovering_ui
        && pointer_in_viewport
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
                let Ok((camera, camera_transform)) = camera_query.single() else {
                    *marquee_state = MarqueeState::default();
                    return;
                };
                let Some(bounds) = camera.logical_viewport_rect() else {
                    *marquee_state = MarqueeState::default();
                    return;
                };
                let min_x = start.x.min(end.x).max(bounds.min.x);
                let max_x = start.x.max(end.x).min(bounds.max.x);
                let min_y = start.y.min(end.y).max(bounds.min.y);
                let max_y = start.y.max(end.y).min(bounds.max.y);

                let mut selected_entities = Vec::new();
                for (entity, global_transform) in &parts_query {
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

                if selection_modifier(&keys) {
                    let mut merged = selection.entities.clone();
                    let existing: bevy::ecs::entity::EntityHashSet = merged.iter().copied().collect();
                    merged.extend(selected_entities.into_iter().filter(|entity| !existing.contains(entity)));
                    if merged != selection.entities {
                        let primary = selection.entity.or_else(|| merged.first().copied());
                        selection.replace_entities(merged);
                        selection.entity = primary;
                    }
                } else {
                    selection.replace_entities(selected_entities);
                }
            }
        }
        marquee_state.active = false;
        marquee_state.start_pos = None;
        marquee_state.current_pos = None;
    }
}
