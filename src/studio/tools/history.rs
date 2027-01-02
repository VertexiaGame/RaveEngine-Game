use super::state::*;
use crate::common::game::bricks::components::Brick;
use crate::common::game::bricks::data::{BrickData, spawn_from_data_with_children};
use crate::studio::gizmos::ToolGizmo;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use bevy::window::{CursorIcon, SystemCursorIcon};
use std::sync::RwLock;

#[derive(Clone, Debug)]
pub enum UndoCommand {
    TransformChange {
        entity: Entity,
        old_transform: Transform,
        new_transform: Transform,
    },
    Spawn {
        entity: Entity,
        data: BrickData,
    },
    Delete {
        entity: Entity,
        data: BrickData,
    },
    ParentChange {
        entity: Entity,
        old_parent: Option<Entity>,
        new_parent: Option<Entity>,
        old_transform: Transform,
        new_transform: Transform,
    },
    Group {
        commands: Vec<UndoCommand>,
    },
}

impl UndoCommand {
    pub fn remap(&mut self, old: Entity, new: Entity) {
        match self {
            UndoCommand::TransformChange { entity, .. } => {
                if *entity == old {
                    *entity = new;
                }
            }
            UndoCommand::Spawn { entity, data } => {
                if *entity == old {
                    *entity = new;
                }
                data.remap(old, new);
            }
            UndoCommand::Delete { entity, data } => {
                if *entity == old {
                    *entity = new;
                }
                data.remap(old, new);
            }
            UndoCommand::ParentChange {
                entity,
                old_parent,
                new_parent,
                ..
            } => {
                if *entity == old {
                    *entity = new;
                }
                if let Some(p) = old_parent {
                    if *p == old {
                        *p = new;
                    }
                }
                if let Some(p) = new_parent {
                    if *p == old {
                        *p = new;
                    }
                }
            }
            UndoCommand::Group { commands } => {
                for command in commands {
                    command.remap(old, new);
                }
            }
        }
    }
}

pub type UndoTransformQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut Transform,
        &'static Name,
        Option<&'static ChildOf>,
        Option<&'static Children>,
        Option<&'static Brick>,
        Option<&'static Mesh3d>,
        Option<
            &'static MeshMaterial3d<
                bevy::pbr::ExtendedMaterial<
                    StandardMaterial,
                    crate::common::game::bricks::studs::ShadowOpacityExtension,
                >,
            >,
        >,
        Option<
            &'static MeshMaterial3d<
                bevy::pbr::ExtendedMaterial<
                    StandardMaterial,
                    crate::common::game::bricks::studs::StudsExtension,
                >,
            >,
        >,
    ),
>;

#[derive(Resource, Default)]
pub struct UndoRedoHistory {
    pub undo_stack: Vec<UndoCommand>,
    pub redo_stack: Vec<UndoCommand>,
}

impl UndoRedoHistory {
    pub fn push_command(&mut self, command: UndoCommand) {
        self.undo_stack.push(command);
        self.redo_stack.clear();
    }

    pub fn push_commands(&mut self, commands: Vec<UndoCommand>) {
        match commands.len() {
            0 => {}
            1 => self.push_command(commands.into_iter().next().unwrap()),
            _ => self.push_command(UndoCommand::Group { commands }),
        }
    }

    pub fn remap_entity(&mut self, old: Entity, new: Entity) {
        for cmd in &mut self.undo_stack {
            cmd.remap(old, new);
        }
        for cmd in &mut self.redo_stack {
            cmd.remap(old, new);
        }
    }
}

pub(crate) fn spawn_tracked(
    commands: &mut Commands,
    data: &mut BrickData,
) -> (Entity, Vec<(Entity, Entity)>) {
    let mut child_remaps = Vec::with_capacity(data.visual_children.len());
    let entity = spawn_from_data_with_children(commands, data, |old, new| {
        child_remaps.push((old, new));
    });
    for &(old, new) in &child_remaps {
        data.remap(old, new);
    }
    (entity, child_remaps)
}

pub(crate) fn delete_with_visual_children(
    commands: &mut Commands,
    entities: impl IntoIterator<Item = Entity>,
    mut capture: impl FnMut(Entity) -> Option<BrickData>,
) -> Vec<UndoCommand> {
    let mut undo = Vec::new();
    let mut targets: Vec<_> = entities.into_iter().map(|entity| (entity, capture(entity))).collect();
    targets.sort_by_key(|(_, data)| data.as_ref().is_none_or(|data| data.tool.is_none()));
    let mut targets = std::collections::VecDeque::from(targets);
    let mut deleted = bevy::ecs::entity::EntityHashSet::default();
    while let Some((entity, data)) = targets.pop_front() {
        if !deleted.insert(entity) {
            continue;
        }
        if let Some(mut data) = data {
            targets.extend(data.visual_children.drain(..).map(|child| (child.entity, capture(child.entity))));
            let mut owned: Vec<_> = data.owned_children.iter().collect();
            while let Some((entity, child)) = owned.pop() {
                deleted.insert(*entity);
                deleted.extend(child.visual_children.iter().map(|visual| visual.entity));
                owned.extend(child.owned_children.iter());
            }
            undo.push(UndoCommand::Delete { entity, data });
        }
        commands.entity(entity).try_despawn();
    }
    undo
}

#[derive(Message, Clone, Copy, Debug)]
pub enum UndoRedoAction {
    Undo,
    Redo,
}

pub fn handle_undo_redo_action(
    mut actions: MessageReader<UndoRedoAction>,
    mut history: ResMut<UndoRedoHistory>,
    mut commands: Commands,
    mut selection: ResMut<Selection>,
    mut query: UndoTransformQuery,
) {
    for action in actions.read() {
        match *action {
            UndoRedoAction::Undo => {
                if let Some(command) = history.undo_stack.pop() {
                    let pushed = apply_command(command, false, &mut history, &mut commands, &mut selection, &mut query);
                    history.redo_stack.push(pushed);
                }
            }
            UndoRedoAction::Redo => {
                if let Some(command) = history.redo_stack.pop() {
                    let pushed = apply_command(command, true, &mut history, &mut commands, &mut selection, &mut query);
                    history.undo_stack.push(pushed);
                }
            }
        }
    }
}

fn apply_command(
    command: UndoCommand,
    redo: bool,
    history: &mut UndoRedoHistory,
    commands: &mut Commands,
    selection: &mut Selection,
    query: &mut UndoTransformQuery,
) -> UndoCommand {
    match command {
        UndoCommand::Group { commands: inner } => {
            let restoring_deletes = !redo && inner.iter().all(|c| matches!(c, UndoCommand::Delete { .. }));
            let restoring_spawns = redo && inner.iter().all(|c| matches!(c, UndoCommand::Spawn { .. }));
            if restoring_deletes || restoring_spawns {
                let mut remaps = Vec::with_capacity(inner.len());
                let mut restored = Vec::with_capacity(inner.len());
                for child in inner {
                    let (old, mut data) = match child {
                        UndoCommand::Delete { entity, data } | UndoCommand::Spawn { entity, data } => (entity, data),
                        _ => unreachable!(),
                    };
                    let parent = data.parent.take();
                    let (new, child_remaps) = spawn_tracked(commands, &mut data);
                    data.parent = parent;
                    remaps.push((old, new));
                    remaps.extend(child_remaps);
                    restored.push((new, data));
                }
                for &(old, new) in &remaps {
                    history.remap_entity(old, new);
                    for (_, data) in &mut restored {
                        data.remap(old, new);
                    }
                }
                let mut mapped = Vec::with_capacity(restored.len());
                for (entity, data) in restored {
                    if let Some(parent) = data.parent {
                        if let Ok(mut parent_commands) = commands.get_entity(parent) {
                            parent_commands.add_child(entity);
                        }
                    }
                    mapped.push(if restoring_deletes {
                        UndoCommand::Delete { entity, data }
                    } else {
                        UndoCommand::Spawn { entity, data }
                    });
                }
                return UndoCommand::Group { commands: mapped };
            }
            let mut mapped = Vec::with_capacity(inner.len());
            for child in inner {
                mapped.push(apply_command(child, redo, history, commands, selection, query));
            }
            UndoCommand::Group { commands: mapped }
        }
        UndoCommand::TransformChange {
            entity,
            old_transform,
            new_transform,
        } => {
            if let Ok((_, mut transform, _, _, _, _, _, _, _)) = query.get_mut(entity) {
                *transform = if redo { new_transform } else { old_transform };
            }
            UndoCommand::TransformChange {
                entity,
                old_transform,
                new_transform,
            }
        }
        UndoCommand::Spawn { entity, mut data } => {
            if redo {
                let (new_entity, child_remaps) = spawn_tracked(commands, &mut data);
                history.remap_entity(entity, new_entity);
                for (old, new) in child_remaps {
                    history.remap_entity(old, new);
                }
                if selection.entity == Some(entity) {
                    selection.entity = Some(new_entity);
                    selection.entities = vec![new_entity];
                }
                UndoCommand::Spawn {
                    entity: new_entity,
                    data,
                }
            } else {
                commands.entity(entity).try_despawn();
                if selection.entity == Some(entity) {
                    selection.entity = None;
                    selection.entities.clear();
                }
                UndoCommand::Spawn { entity, data }
            }
        }
        UndoCommand::Delete { entity, mut data } => {
            if redo {
                commands.entity(entity).try_despawn();
                if selection.entity == Some(entity) {
                    selection.entity = None;
                    selection.entities.clear();
                }
                UndoCommand::Delete { entity, data }
            } else {
                let (new_entity, child_remaps) = spawn_tracked(commands, &mut data);
                history.remap_entity(entity, new_entity);
                for (old, new) in child_remaps {
                    history.remap_entity(old, new);
                }
                if selection.entity == Some(entity) {
                    selection.entity = Some(new_entity);
                    selection.entities = vec![new_entity];
                }
                UndoCommand::Delete {
                    entity: new_entity,
                    data,
                }
            }
        }
        UndoCommand::ParentChange {
            entity,
            old_parent,
            new_parent,
            old_transform,
            new_transform,
        } => {
            if let Ok((_, mut transform, _, _, _, _, _, _, _)) = query.get_mut(entity) {
                *transform = if redo { new_transform } else { old_transform };
            }
            let target_parent = if redo { new_parent } else { old_parent };
            if let Some(parent) = target_parent {
                if commands.get_entity(entity).is_ok() {
                    if let Ok(mut p_cmd) = commands.get_entity(parent) {
                        p_cmd.add_child(entity);
                    }
                }
            } else {
                if let Ok(mut e_cmd) = commands.get_entity(entity) {
                    e_cmd.remove::<ChildOf>();
                }
            }
            UndoCommand::ParentChange {
                entity,
                old_parent,
                new_parent,
                old_transform,
                new_transform,
            }
        }
    }
}

#[cfg(test)]
mod group_tests {
    use super::*;

    fn data(name: &str, parent: Option<Entity>) -> BrickData {
        BrickData {
            detectors: Vec::new(),
            detector: None,
            server_script: None,
            tool: None,
            owned_children: Vec::new(),
            global_transform: None,
            spawn_location: None,
            texture: None,
            image: None,
            visual_children: Vec::new(),
            transform: Transform::default(),
            name: name.to_string(),
            is_brick: true,
            shape: Default::default(),
            mesh: None,
            mesh_asset: None,
            sound_asset: None,
            standard_material: None,
            studs_material: None,
            parent,
            physics: None,
            studs: true,
            disable_bevel: false,
            color: None,
            material: Default::default(),
        }
    }

    #[test]
    fn grouped_delete_undo_and_redo_preserve_hierarchy() {
        let mut app = App::new();
        app.init_resource::<UndoRedoHistory>()
            .init_resource::<Selection>()
            .add_message::<UndoRedoAction>()
            .add_systems(Update, handle_undo_redo_action);
        let parent = app.world_mut().spawn_empty().id();
        let child = app.world_mut().spawn_empty().id();
        app.world_mut().despawn(child);
        app.world_mut().despawn(parent);
        app.world_mut().resource_mut::<UndoRedoHistory>().push_commands(vec![
            UndoCommand::Delete { entity: child, data: data("child", Some(parent)) },
            UndoCommand::Delete { entity: parent, data: data("parent", None) },
        ]);
        app.world_mut().write_message(UndoRedoAction::Undo);
        app.update();
        let mut query = app.world_mut().query::<(Entity, &Name, Option<&ChildOf>)>();
        let entities: Vec<_> = query.iter(app.world()).map(|(e, n, p)| (e, n.to_string(), p.map(|p| p.parent()))).collect();
        let restored_parent = entities.iter().find(|(_, name, _)| name == "parent").unwrap().0;
        assert_eq!(entities.iter().find(|(_, name, _)| name == "child").unwrap().2, Some(restored_parent));
        app.world_mut().write_message(UndoRedoAction::Redo);
        app.update();
        assert!(query.iter(app.world()).next().is_none());
        app.world_mut().write_message(UndoRedoAction::Undo);
        app.update();
        assert_eq!(query.iter(app.world()).count(), 2);
    }
}
