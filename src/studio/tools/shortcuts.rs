use super::history::*;
use super::selection::*;
use super::state::*;
use crate::common::game::assets::components::{Image as ImageAsset, Mesh as MeshAsset, Sound};
use crate::common::game::bricks::components::Brick;
use crate::common::game::bricks::data::capture_brick_data;
use crate::common::game::physics::PhysicsSimulationState;
use crate::studio::ui::CopiedEntityBuffer;
use bevy::camera::primitives::Aabb;
use bevy::camera_controller::free_camera::{FreeCamera, FreeCameraState};
use bevy::prelude::*;

#[derive(Clone, Copy, Message)]
pub enum StudioEditAction {
    Cut,
    Copy,
    Paste,
    Duplicate,
    Delete,
    SelectAll,
    FocusSelection,
}

pub fn handle_keyboard_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut undo_redo: MessageWriter<UndoRedoAction>,
    mut edits: MessageWriter<StudioEditAction>,
    mut next_tool: ResMut<NextState<ToolState>>,
    current_tool: Res<State<ToolState>>,
    mut selection: ResMut<Selection>,
    mut snap: ResMut<SnapConfig>,
    mut context_menu: ResMut<CanvasContextMenu>,
    mut marquee: ResMut<MarqueeState>,
    drag: Res<DragState>,
    part_drag: Res<PartDragState>,
    physics_state: Res<PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    mut contexts: bevy_egui::EguiContexts,
) {
    if *physics_state == PhysicsSimulationState::Running
        || playtest.is_some_and(|p| p.active)
        || drag.active
        || part_drag.active
        || mouse_buttons.pressed(MouseButton::Right)
    {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else { return };
    if ctx.egui_wants_keyboard_input() || keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]) {
        return;
    }

    if keys.just_pressed(KeyCode::Escape) {
        if marquee.start_pos.is_some() {
            *marquee = MarqueeState::default();
        } else if context_menu.position.is_some() {
            *context_menu = CanvasContextMenu::default();
        } else {
            *selection = Selection::default();
        }
        return;
    }

    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let number = [
        [KeyCode::Digit1, KeyCode::Numpad1],
        [KeyCode::Digit2, KeyCode::Numpad2],
        [KeyCode::Digit3, KeyCode::Numpad3],
        [KeyCode::Digit4, KeyCode::Numpad4],
    ]
    .into_iter()
    .position(|pair| keys.any_just_pressed(pair));
    if let Some(number) = number {
        let tool = if ctrl {
            [
                ToolState::None,
                ToolState::Move,
                ToolState::Size,
                ToolState::Rotate,
            ][number]
        } else {
            let tool = [
                ToolState::Move,
                ToolState::Rotate,
                ToolState::Size,
                ToolState::Rotate,
            ][number];
            if number < 3 && tool == *current_tool.get() {
                ToolState::None
            } else {
                tool
            }
        };
        next_tool.set(tool);
        return;
    }

    let edit = if ctrl {
        if keys.just_pressed(KeyCode::KeyY) || (shift && keys.just_pressed(KeyCode::KeyZ)) {
            undo_redo.write(UndoRedoAction::Redo);
        } else if keys.just_pressed(KeyCode::KeyZ) {
            undo_redo.write(UndoRedoAction::Undo);
        }
        [
            (KeyCode::KeyA, StudioEditAction::SelectAll),
            (KeyCode::KeyC, StudioEditAction::Copy),
            (KeyCode::KeyD, StudioEditAction::Duplicate),
            (KeyCode::KeyV, StudioEditAction::Paste),
            (KeyCode::KeyX, StudioEditAction::Cut),
        ]
        .into_iter()
        .find_map(|(key, action)| keys.just_pressed(key).then_some(action))
    } else if keys.any_just_pressed([KeyCode::Delete, KeyCode::Backspace]) {
        Some(StudioEditAction::Delete)
    } else if keys.just_pressed(KeyCode::KeyF) {
        Some(StudioEditAction::FocusSelection)
    } else {
        if keys.just_pressed(KeyCode::KeyG) {
            snap.enabled = !snap.enabled;
        }
        None
    };
    if let Some(edit) = edit {
        edits.write(edit);
    }
}

pub fn handle_studio_edit_actions(
    mut edits: MessageReader<StudioEditAction>,
    mut selection: ResMut<Selection>,
    mut commands: Commands,
    mut history: ResMut<UndoRedoHistory>,
    mut clipboard: ResMut<CopiedEntityBuffer>,
    physics_state: Res<PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    drag: Res<DragState>,
    part_drag: Res<PartDragState>,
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
        Query<&ImageAsset>,
        Query<&crate::common::game::bricks::components::SpawnLocation>,
        Query<&crate::common::game::tools::Tool>,
        Query<(), With<crate::common::game::tools::StarterPack>>,
        Query<(&crate::scripting::ecs::ServerScript, Option<&ChildOf>)>,
        Query<&crate::common::game::detectors::ClickDetector>,
    ),

    mut camera_query: Query<
        (&Camera, &Projection, &mut Transform, &mut FreeCameraState),
        With<Camera3d>,
    >,
    focus_targets: Query<(&GlobalTransform, Option<&Aabb>), Without<FreeCamera>>,
    buildables: Query<
        Entity,
        (
            With<Name>,
            With<Transform>,
            Or<(With<Brick>, With<MeshAsset>, With<Sound>)>,
        ),
    >,
    hierarchy: Query<&Children>,
    named: Query<&Name>,
) {
    use crate::common::game::bricks::data::BrickData;
    let (studs, colors, materials, meshes, sounds, textures, images, spawns, tools, starter_pack, scripts, detectors) = data_queries;
    let capture_part = |entity| {
        if let Ok((script, parent)) = scripts.get(entity) {
            return Some(BrickData::tool_script(
                named.get(entity).ok()?,
                script,
                parent.map(ChildOf::parent),
            ));
        }
        capture_brick_data(
            entity,
            &entities_query,
            &studs,
            &colors,
            &materials,
            &meshes,
            &sounds,
            &textures,
            |entity| images.get(entity).ok().copied(),
            &spawns,
            &detectors,
        )
    };
    let capture = |entity| {
        if starter_pack.contains(entity) { return None; }
        if let Ok(&settings) = tools.get(entity) {
            crate::common::game::bricks::data::capture_tool_tree(entity, settings, &hierarchy, capture_part)
        } else {
            capture_part(entity)
        }
    };
    for &edit in edits.read() {
        if *physics_state == PhysicsSimulationState::Running
            || playtest.as_ref().is_some_and(|p| p.active)
            || drag.active
            || part_drag.active
        {
            continue;
        }
        match edit {
            StudioEditAction::Cut | StudioEditAction::Copy => {
                let cutting = matches!(edit, StudioEditAction::Cut);
                if cutting && selection.entities.len() != 1 {
                    continue;
                }
                let Some(entity) = selection.entity else {
                    continue;
                };
                let Some(data) = capture(entity).filter(|data| {
                    data.is_brick
                        || data.mesh_asset.is_some()
                        || data.sound_asset.is_some()
                        || data.texture.is_some()
                        || data.image.is_some()
                        || data.tool.is_some()
                        || data.server_script.is_some()
                        || data.detector.is_some()
                }) else {
                    continue;
                };
                if cutting && data.tool.is_none()
                    && hierarchy.iter_descendants(entity).any(|child| {
                        named.contains(child)
                            && !data
                                .visual_children
                                .iter()
                                .any(|visual| visual.entity == child)
                    })
                {
                    continue;
                }
                clipboard.0 = Some(data);
                if cutting {
                    let undo = delete_with_visual_children(&mut commands, [entity], capture);
                    history.push_commands(undo);
                    *selection = Selection::default();
                }
            }
            StudioEditAction::Paste => {
                clipboard.paste(
                    &mut commands, &mut history, &mut selection, 2.0 * 0.28,
                    named.iter().map(ToString::to_string).collect(),
                );
            }
            StudioEditAction::Duplicate => {
                let targets = selection.entities.clone();
                duplicate_selection(
                    &mut commands,
                    &mut selection,
                    &mut history,
                    targets,
                    capture,
                    named.iter().map(ToString::to_string).collect(),
                );
            }
            StudioEditAction::Delete => {
                if !selection.entities.is_empty() {
                    let undo = delete_with_visual_children(
                        &mut commands,
                        selection.entities.drain(..).filter(|&entity| !starter_pack.contains(entity)),
                        capture,
                    );
                    *selection = Selection::default();
                    history.push_commands(undo);
                }
            }
            StudioEditAction::SelectAll => {
                selection.replace_entities(buildables.iter().collect());
            }
            StudioEditAction::FocusSelection => {
                focus_camera_on_selection(&selection, &focus_targets, &mut camera_query);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::game::assets::components::{ImageFace, Texture};
    use crate::common::game::bricks::components::BrickShapeComponent;

    fn studio_edits() -> App {
        let mut app = App::new();
        app.init_resource::<DragState>()
            .init_resource::<PartDragState>()
            .init_resource::<Selection>()
            .init_resource::<UndoRedoHistory>()
            .init_resource::<CopiedEntityBuffer>()
            .init_resource::<PhysicsSimulationState>()
            .add_message::<StudioEditAction>()
            .add_message::<UndoRedoAction>()
            .add_systems(Update, (handle_studio_edit_actions, handle_undo_redo_action).chain());
        app
    }

    fn find_named(world: &mut World, name: &str) -> Entity {
        world
            .query::<(Entity, &Name)>()
            .iter(world)
            .find(|(_, entity_name)| entity_name.as_str() == name)
            .map(|(entity, _)| entity)
            .unwrap_or_else(|| panic!("missing {name}"))
    }

    fn image_children(world: &World, parent: Entity) -> Vec<ImageAsset> {
        world
            .get::<Children>(parent)
            .into_iter()
            .flat_map(Children::iter)
            .filter_map(|child| world.get::<ImageAsset>(child).copied())
            .collect()
    }

    #[test]
    fn tool_copy_and_undo_preserve_the_handle_and_starter_pack_parent() {
        use crate::common::game::tools::{StarterPack, Tool, ToolModel, new_tool, spawn_tool_model};

        let mut app = studio_edits();
        let world = app.world_mut();
        let pack = world.spawn((Name::new("StarterPack"), StarterPack)).id();
        let tool = new_tool(Transform::IDENTITY, true);
        let (root, _) = spawn_tool_model(&mut world.commands(), &tool, ToolModel::Studio, Some((pack, tool.transform)));
        world.flush();
        world.resource_mut::<Selection>().replace_entities(vec![root]);
        world.write_message(StudioEditAction::Copy);
        world.write_message(StudioEditAction::Paste);
        app.update();

        let world = app.world_mut();
        let copied = world.resource::<Selection>().entity.unwrap();
        assert_ne!(copied, root);
        assert_eq!(world.get::<ChildOf>(copied).unwrap().parent(), pack);
        let handle = world.get::<Children>(copied).unwrap()[0];
        assert_eq!(world.get::<Name>(handle).unwrap().as_str(), "Handle");
        world.resource_mut::<Selection>().replace_entities(vec![handle, copied]);
        world.write_message(StudioEditAction::Delete);
        world.write_message(UndoRedoAction::Undo);
        app.update();

        let world = app.world_mut();
        let tools: Vec<_> = world.query_filtered::<(Entity, &Children), With<Tool>>().iter(world).collect();
        assert_eq!(tools.len(), 2);
        assert!(tools.iter().all(|(entity, children)| {
            world.get::<ChildOf>(*entity).unwrap().parent() == pack && children.len() == 1
        }));
    }

    #[test]
    fn duplicate_parts_keeps_one_face_image_per_head_through_undo_redo() {
        let mut app = studio_edits();
        let world = app.world_mut();
        let body = world.spawn((Brick, Transform::default(), Name::new("Body"))).id();
        let head = world
            .spawn((
                Brick,
                BrickShapeComponent::default(),
                Transform::default(),
                Name::new("Head"),
                ChildOf(body),
            ))
            .id();
        let image = ImageAsset { asset_id: 123, face: Some(ImageFace::Front) };
        let face = world
            .spawn((image, Transform::default(), Name::new("Face"), ChildOf(head)))
            .id();
        let texture = Texture { asset_id: 456, is_decal: true };
        world.spawn((texture, Name::new("Texture"), ChildOf(head)));
        world.spawn(Name::new("Head - Copy"));
        world.resource_mut::<Selection>().replace_entities(vec![head, body, face]);

        world.write_message(StudioEditAction::Duplicate);
        app.update();

        let copied_head = find_named(app.world_mut(), "Head - Copy 2");
        let copied_body = find_named(app.world_mut(), "Body - Copy");
        let world = app.world();
        assert_eq!(world.resource::<Selection>().entities.len(), 2);
        assert_eq!(world.get::<ChildOf>(copied_head).unwrap().parent(), copied_body);
        assert_eq!(world.get::<ChildOf>(face).unwrap().parent(), head);
        assert_eq!(image_children(world, head), [image]);
        assert_eq!(image_children(world, copied_head), [image]);
        assert!(world.get::<Children>(copied_head).unwrap().iter().any(|child| {
            world.get::<Texture>(child) == Some(&texture)
        }));

        app.world_mut().write_message(UndoRedoAction::Undo);
        app.update();
        assert!(!app.world().entities().contains(copied_head));
        assert_eq!(image_children(app.world(), head), [image]);
        app.world_mut().write_message(UndoRedoAction::Redo);
        app.update();
        let restored_head = find_named(app.world_mut(), "Head - Copy 2");
        assert_eq!(image_children(app.world(), restored_head), [image]);

        app.world_mut().resource_mut::<Selection>().replace_entities(vec![restored_head]);
        app.world_mut().write_message(StudioEditAction::Delete);
        app.update();
        assert!(!app.world().entities().contains(restored_head));
        app.world_mut().write_message(UndoRedoAction::Undo);
        app.update();
        let restored_head = find_named(app.world_mut(), "Head - Copy 2");
        assert_eq!(image_children(app.world(), restored_head), [image]);
    }

    #[test]
    fn redo_targets_the_restored_decal_after_copying_its_part() {
        let mut app = studio_edits();
        let world = app.world_mut();
        let part = world.spawn((Brick, Transform::default(), Name::new("Part"))).id();
        world.spawn((ImageAsset::default(), Transform::default(), Name::new("Face"), ChildOf(part)));
        world.resource_mut::<Selection>().replace_entities(vec![part]);
        world.write_message(StudioEditAction::Copy);
        world.write_message(StudioEditAction::Paste);
        app.update();

        let copied_part = find_named(app.world_mut(), "Part - Copy");
        let world = app.world_mut();
        let decal = world.get::<Children>(copied_part).unwrap().iter().next().unwrap();
        world.resource_mut::<Selection>().replace_entities(vec![decal]);
        world.write_message(StudioEditAction::Delete);
        app.update();

        for action in [
            UndoRedoAction::Undo,
            UndoRedoAction::Undo,
            UndoRedoAction::Redo,
            UndoRedoAction::Redo,
        ] {
            app.world_mut().write_message(action);
            app.update();
        }
        let restored_part = find_named(app.world_mut(), "Part - Copy");
        assert!(image_children(app.world(), restored_part).is_empty());
        assert_eq!(image_children(app.world(), part), [ImageAsset::default()]);
    }
}
