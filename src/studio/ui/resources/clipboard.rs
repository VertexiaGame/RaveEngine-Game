use crate::common::game::bricks::data::BrickData;
use crate::studio::tools::{Selection, UndoCommand, UndoRedoHistory, spawn_tracked};
use bevy::prelude::*;
use std::collections::HashSet;

#[derive(Resource, Default)]
pub struct CopiedEntityBuffer(pub(crate) Option<BrickData>);

impl CopiedEntityBuffer {
    pub(crate) fn paste(
        &self,
        commands: &mut Commands,
        history: &mut UndoRedoHistory,
        selection: &mut Selection,
        offset: f32,
        mut names: HashSet<String>,
    ) {
        let Some(mut data) = self.0.clone() else {
            return;
        };
        if data.texture.is_some()
            || ((data.image.is_some() || data.server_script.is_some()) && data.parent.is_some())
        {
            let Some(parent) = data.parent else { return };
            if commands.get_entity(parent).is_err() {
                return;
            }
        } else if data.server_script.is_none() {
            if data.tool.is_none() && data.parent.take().is_some() {
                if let Some(global) = data.global_transform {
                    data.transform = global.compute_transform();
                }
            }
            data.transform.translation += Vec3::new(offset, 0.0, offset);
        }
        data.global_transform = None;
        data.name = crate::studio::tools::copy_name(&data.name, &mut names);
        let (entity, _) = spawn_tracked(commands, &mut data);
        history.push_command(UndoCommand::Spawn { entity, data });
        selection.replace_entities(vec![entity]);
    }
}

#[derive(Resource, Default)]
pub struct HierarchyDraggedEntity {
    pub(crate) icon: bevy_egui::egui::TextureId,
    pub entity: Option<Entity>,
}
