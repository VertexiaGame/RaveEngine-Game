use crate::common::core::vrtx::{VrtxScript, VrtxTool};
use crate::common::game::assets::components::Mesh as MeshAsset;
use crate::common::game::bricks::components::Brick;
use crate::common::game::tools::{StarterPack, Tool, ToolModel, spawn_tool_model};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy_egui::egui;

use super::{UiQueries, UiResources, UiStateResources};

#[derive(SystemParam)]
pub struct ToolScene<'w, 's> {
    roots: Query<
        'w,
        's,
        (
            Entity,
            &'static Tool,
            &'static Name,
            &'static GlobalTransform,
        ),
        (Without<lightyear::prelude::Replicated>, Without<crate::client::tool_scripts::ClientToolInstance>),
    >,
    starter_pack:
        Query<'w, 's, Entity, (With<StarterPack>, Without<lightyear::prelude::Replicated>)>,
    children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, &'static ChildOf>,
    names: Query<'w, 's, &'static Name>,
    geometry: Query<'w, 's, (), Or<(With<Brick>, With<MeshAsset>)>>,
    meshes: Query<'w, 's, (), With<MeshAsset>>,
    scripts: Query<'w, 's, &'static crate::scripting::ecs::ServerScript>,
    local_scripts: Query<'w, 's, &'static crate::scripting::ecs::LocalScript>,
    module_scripts: Query<'w, 's, &'static crate::scripting::ecs::ModuleScript>,
    pub(crate) detectors: Query<'w, 's, &'static crate::common::game::detectors::ClickDetector>,
}

impl ToolScene<'_, '_> {
    pub(crate) fn snapshot_detectors(&self, parent: Entity) -> Vec<crate::common::core::vrtx::VrtxDetector> {
        crate::common::core::vrtx::VrtxDetector::snapshot(self.children.get(parent).ok(), |child| {
            Some((self.names.get(child).ok()?, self.detectors.get(child).ok()?))
        })
    }

    pub fn starter_pack(&self) -> Option<Entity> {
        self.starter_pack.iter().next()
    }

    pub fn is_tool(&self, entity: Entity) -> bool {
        self.roots.contains(entity)
    }

    pub fn is_starter_pack(&self, entity: Entity) -> bool {
        self.starter_pack.contains(entity)
    }

    pub fn in_starter_pack(&self, entity: Entity) -> bool {
        self.parents
            .iter_ancestors(entity)
            .any(|parent| self.is_starter_pack(parent))
    }

    pub fn set_handle(&self, commands: &mut Commands, entity: Entity) -> bool {
        let Some(tool) = self.handle_candidate_parent(entity) else {
            return false;
        };
        for previous in self.handles(tool) {
            let name = if self.meshes.contains(previous) {
                "Mesh"
            } else {
                "Part"
            };
            commands.entity(previous).insert(Name::new(name));
        }
        commands
            .entity(entity)
            .insert(Name::new(crate::common::game::tools::HANDLE_NAME));
        true
    }

    pub fn can_set_handle(&self, entity: Entity) -> bool {
        self.handle_candidate_parent(entity).is_some()
    }

    fn handle_candidate_parent(&self, entity: Entity) -> Option<Entity> {
        if !self.geometry.contains(entity)
            || self
                .names
                .get(entity)
                .is_ok_and(|name| name.as_str() == crate::common::game::tools::HANDLE_NAME)
        {
            return None;
        }
        self.parents
            .get(entity)
            .ok()
            .map(ChildOf::parent)
            .filter(|&parent| self.is_tool(parent))
    }

    pub fn owns_script(&self, entity: Entity) -> bool {
        (self.scripts.contains(entity) || self.local_scripts.contains(entity) || self.module_scripts.contains(entity))
            && self
                .parents
                .get(entity)
                .is_ok_and(|parent| self.is_tool(parent.parent()))
    }

    pub(crate) fn capture_script(
        &self,
        entity: Entity,
    ) -> Option<crate::common::game::bricks::data::BrickData> {
        let script = self.script_data(entity)?;
        Some(crate::common::game::bricks::data::BrickData {
            server_script: Some(script.clone()),
            ..crate::common::game::bricks::data::BrickData::object(
                script.name,
                self.parents.get(entity).ok().map(ChildOf::parent),
            )
        })
    }

    fn script_data(&self, entity: Entity) -> Option<VrtxScript> {
        let name = self.names.get(entity).ok()?;
        if let Ok(script) = self.scripts.get(entity) {
            return Some(VrtxScript {
                name: name.to_string(), script_type: 0, code: script.code.clone(),
                parent_name: None, enabled: script.enabled,
            });
        }
        crate::common::game::tools::client_tool_script(
            name, self.local_scripts.get(entity).ok(), self.module_scripts.get(entity).ok(),
        )
    }

    pub(crate) fn tool_owner(&self, entity: Entity) -> Option<Entity> {
        std::iter::once(entity)
            .chain(self.parents.iter_ancestors(entity))
            .find(|&ancestor| self.is_tool(ancestor))
    }

    pub(crate) fn selected_tools(
        &self,
        selection: &crate::studio::tools::Selection,
    ) -> Vec<Entity> {
        selection
            .entity
            .into_iter()
            .chain(selection.entities.iter().copied())
            .filter(|&entity| self.is_tool(entity) || self.is_geometry(entity))
            .filter_map(|entity| self.tool_owner(entity))
            .collect()
    }

    pub(crate) fn is_handle(&self, entity: Entity) -> bool {
        self.is_geometry(entity)
            && self
                .names
                .get(entity)
                .is_ok_and(|name| name.as_str() == crate::common::game::tools::HANDLE_NAME)
            && self
                .parents
                .get(entity)
                .is_ok_and(|parent| self.is_tool(parent.parent()))
    }

    pub(crate) fn is_geometry(&self, entity: Entity) -> bool {
        self.geometry.contains(entity)
    }

    pub(crate) fn handles(&self, tool: Entity) -> impl Iterator<Item = Entity> + '_ {
        self.children
            .get(tool)
            .into_iter()
            .flat_map(Children::iter)
            .filter(|&part| self.is_handle(part))
    }

    pub(crate) fn tools(&self) -> impl Iterator<Item = (Entity, &Tool)> + '_ {
        self.roots.iter().map(|(entity, tool, ..)| (entity, tool))
    }

    pub fn owns(&self, entity: Entity) -> bool {
        self.tool_owner(entity).is_some()
    }

    pub(crate) fn geometry_poses(
        &self,
        root: Entity,
        mut local_pose: impl FnMut(Entity) -> Option<Transform>,
    ) -> Vec<(Entity, Transform)> {
        let mut geometry = Vec::new();
        let mut pending = vec![(root, Transform::IDENTITY)];
        while let Some((parent, pose)) = pending.pop() {
            if let Ok(children) = self.children.get(parent) {
                for child in children.iter() {
                    let local = local_pose(child);
                    let pose = local.map_or(pose, |local| pose.mul_transform(local));
                    if local.is_some() && self.is_geometry(child) {
                        geometry.push((child, pose));
                    }
                    pending.push((child, pose));
                }
            }
        }
        geometry
    }

    pub fn snapshot(
        &self,
        mut local_pose: impl FnMut(Entity) -> Option<Transform>,
        mut capture: impl FnMut(Entity, Transform, &mut VrtxTool),
    ) -> Vec<VrtxTool> {
        let mut roots: Vec<_> = self.roots.iter().collect();
        roots.sort_by_key(|(entity, _, name, ..)| {
            (self.in_starter_pack(*entity), name.as_str(), *entity)
        });
        roots
            .into_iter()
            .map(|(root, settings, name, pose)| {
                let mut tool = VrtxTool {
                    name: name.to_string(),
                    transform: pose.compute_transform(),
                    settings: *settings,
                    starter_pack: self.in_starter_pack(root),
                    scripts: Vec::new(),
                    bricks: Vec::new(),
                    meshes: Vec::new(),
                };
                if let Ok(children) = self.children.get(root) {
                    for entity in children.iter() {
                        if let Some(script) = self.script_data(entity) {
                            tool.scripts.push(script);
                        }
                    }
                }
                for (entity, pose) in self.geometry_poses(root, &mut local_pose) {
                    capture(entity, pose, &mut tool);
                }
                tool
            })
            .collect()
    }

    pub fn despawn(&self, commands: &mut Commands) {
        for (root, ..) in &self.roots {
            commands.entity(root).try_despawn();
        }
    }
}

pub(crate) fn setup_starter_pack(mut commands: Commands) {
    StarterPack::spawn(&mut commands);
}

pub(crate) fn restore_tools(
    commands: &mut Commands,
    starter_pack: Option<Entity>,
    tools: impl IntoIterator<Item = VrtxTool>,
) {
    for tool in tools {
        let parent = tool
            .starter_pack
            .then_some(starter_pack)
            .flatten()
            .map(|entity| (entity, tool.transform));
        spawn_tool_model(commands, &tool, ToolModel::Studio, parent);
    }
}

pub(crate) fn capture_playtest_tools(
    queries: &UiQueries,
    colors: &Query<&mut crate::common::game::bricks::components::BrickColor>,
    physics_backups: &Query<&crate::common::game::physics::TransformBackup>,
) -> Vec<crate::common::game::bricks::data::BrickData> {
    use crate::common::game::bricks::data::{capture_brick_data, capture_tool_tree};
    let scene = &queries.tool_scene;
    scene
        .roots
        .iter()
        .filter_map(|(root, &settings, ..)| {
            capture_tool_tree(root, settings, &scene.children, |entity| {
                if let Some(script) = scene.capture_script(entity) {
                    return Some(script);
                }
                let mut data = capture_brick_data(
                    entity,
                    &queries.entities_query,
                    &queries.studs_query,
                    colors,
                    &queries.brick_materials,
                    &queries.mesh_asset_query,
                    &queries.sound_asset_query,
                    &queries.texture_asset_query,
                    |entity| {
                        queries
                            .image_entities_query
                            .get(entity)
                            .ok()
                            .and_then(|row| row.3.copied())
                    },
                    &queries.spawn_locations,
                    &scene.detectors,
                )?;
                if let Ok(backup) = physics_backups.get(entity) {
                    data.transform = backup.0;
                }
                Some(data)
            })
        })
        .collect()
}

pub(crate) use crate::common::game::tools::record_tool_part as capture_part;

pub(crate) fn snapshot(
    queries: &UiQueries,
    colors: &Query<&mut crate::common::game::bricks::components::BrickColor>,
) -> Vec<VrtxTool> {
    queries.tool_scene.snapshot(
        |entity| queries.entities_query.get(entity).ok().map(|row| *row.1),
        |entity, transform, tool| {
            if let Ok((_, _, name, _, _, brick, shape, _, _, _, _, physics)) =
                queries.entities_query.get(entity)
            {
                capture_part(
                    tool,
                    name,
                    transform,
                    shape,
                    brick.is_some(),
                    queries.mesh_asset_query.get(entity).ok(),
                    physics,
                    colors
                        .get(entity)
                        .map_or(Color::srgb(0.84, 0.24, 0.16), |color| color.color),
                    queries
                        .brick_materials
                        .get(entity)
                        .copied()
                        .unwrap_or_default(),
                    queries
                        .studs_query
                        .get(entity)
                        .map_or(true, |studs| studs.enabled),
                    queries.tool_scene.snapshot_detectors(entity),
                );
            }
        },
    )
}

pub(crate) fn insert_tool(
    commands: &mut Commands,
    history: &mut crate::studio::tools::UndoRedoHistory,
    selection: &mut crate::studio::tools::Selection,
    starter_pack: Option<Entity>,
    position: Vec3,
) {
    use crate::common::game::bricks::data::{BrickData, spawn_from_data};
    let data = BrickData {
        tool: Some(Tool::default()),
        transform: Transform::from_translation(position),
        ..BrickData::object("Tool", starter_pack)
    };
    let entity = spawn_from_data(commands, &data);
    history.push_command(crate::studio::tools::UndoCommand::Spawn { entity, data });
    selection.replace_entities(vec![entity]);
}

pub(crate) fn draw_properties(
    ui: &mut egui::Ui,
    res: &mut UiResources,
    state: &mut UiStateResources,
    queries: &UiQueries,
) -> bool {
    let Some((entity, settings, name, _)) = state
        .selection
        .entity
        .and_then(|entity| queries.tool_scene.roots.get(entity).ok())
    else {
        return false;
    };
    ui.heading("Tool");
    let mut edited_name = name.to_string();
    if ui.text_edit_singleline(&mut edited_name).changed() {
        res.commands.entity(entity).insert(Name::new(edited_name));
    }
    let mut updated = *settings;
    ui.checkbox(&mut updated.enabled, "Enabled");
    ui.add_enabled(
        !queries.tool_scene.in_starter_pack(entity),
        egui::Checkbox::new(&mut updated.disable_step_pickup, "DisableStepPickup"),
    );
    let scene = &queries.tool_scene;
    let handles: Vec<_> = scene.handles(entity).collect();
    match handles.as_slice() {
        [] => {
            if ui
                .button("Add Handle")
                .on_hover_text("Add the part the left hand will grip")
                .clicked()
            {
                use crate::common::game::bricks::data::{BrickData, spawn_from_data};
                let data = BrickData {
                    is_brick: true,
                    transform: Transform::IDENTITY.with_scale(Vec3::new(0.55, 1.5, 0.55)),
                    studs: false,
                    ..BrickData::object(crate::common::game::tools::HANDLE_NAME, Some(entity))
                };
                let handle = spawn_from_data(&mut res.commands, &data);
                res.history
                    .push_command(crate::studio::tools::UndoCommand::Spawn {
                        entity: handle,
                        data,
                    });
                state.selection.replace_entities(vec![handle]);
            }
        }
        [handle] => {
            if ui
                .button("Select Handle")
                .on_hover_text(
                    "Move or rotate the Handle to adjust how the character holds the tool",
                )
                .clicked()
            {
                state.selection.replace_entities(vec![*handle]);
            }
        }
        _ => {
            ui.label("Keep one direct child named Handle.");
        }
    }
    if updated != *settings {
        res.commands.entity(entity).insert(updated);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn tool_placement_follows_the_service_parent_when_saved() {
        let mut world = World::new();
        let pack = world.spawn((Name::new("StarterPack"), StarterPack)).id();
        let mut history = crate::studio::tools::UndoRedoHistory::default();
        let mut selection = crate::studio::tools::Selection::default();
        insert_tool(
            &mut world.commands(),
            &mut history,
            &mut selection,
            Some(pack),
            Vec3::ONE,
        );
        world.flush();
        let tool = selection.entity.unwrap();
        assert_eq!(world.get::<ChildOf>(tool).unwrap().parent(), pack);
        assert!(world.get::<Children>(tool).is_none());
        assert_eq!(history.undo_stack.len(), 1);
        let snapshot = |scene: ToolScene| scene.snapshot(|_| None, |_, _, _| {});
        assert!(world.run_system_once(snapshot).unwrap()[0].starter_pack);
        world.entity_mut(tool).remove::<ChildOf>();
        assert!(!world.run_system_once(snapshot).unwrap()[0].starter_pack);
    }
}
