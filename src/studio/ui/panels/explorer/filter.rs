use crate::common::game::bricks::components::Brick;
use crate::studio::tools::Selection;
use crate::studio::ui::CopiedEntityBuffer;
use crate::studio::ui::HierarchyDraggedEntity;
use crate::studio::ui::panels::context_menu::draw_entity_context_menu;
use crate::studio::ui::resources::ActiveScriptEditor;
use crate::studio::ui::tool_objects::ToolScene;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;
use std::collections::HashSet;

pub(crate) fn is_managed_entity(
    entity: Entity,
    query: &Query<
        (
            Entity,
            &Name,
            Option<&ChildOf>,
            Option<&Children>,
            Option<&Brick>,
            Option<&crate::scripting::ecs::ServerScript>,
            Option<&crate::scripting::ecs::LocalScript>,
            Option<&crate::scripting::ecs::ModuleScript>,
            Option<&crate::common::game::assets::components::Image>,
            Option<&crate::common::game::assets::components::Texture>,
            Option<&crate::common::game::assets::components::Mesh>,
            Option<&crate::common::game::assets::components::Sound>,
        ),
        Without<Camera3d>,
    >,
    scene: &ToolScene,
) -> bool {
    if scene.is_tool(entity) || scene.is_starter_pack(entity) || scene.detectors.contains(entity) {
        return true;
    }
    if let Ok((
        _,
        name,
        _,
        _,
        brick_opt,
        s_opt,
        l_opt,
        m_opt,
        image_opt,
        texture_opt,
        mesh_opt,
        sound_opt,
    )) = query.get(entity)
    {
        name.as_str() == "Baseplate"
            || brick_opt.is_some()
            || s_opt.is_some()
            || l_opt.is_some()
            || m_opt.is_some()
            || image_opt.is_some()
            || texture_opt.is_some()
            || mesh_opt.is_some()
            || sound_opt.is_some()
    } else {
        false
    }
}

pub(crate) fn is_descendant(
    child: Entity,
    parent: Entity,
    query: &Query<
        (
            Entity,
            &Name,
            Option<&ChildOf>,
            Option<&Children>,
            Option<&Brick>,
            Option<&crate::scripting::ecs::ServerScript>,
            Option<&crate::scripting::ecs::LocalScript>,
            Option<&crate::scripting::ecs::ModuleScript>,
            Option<&crate::common::game::assets::components::Image>,
            Option<&crate::common::game::assets::components::Texture>,
            Option<&crate::common::game::assets::components::Mesh>,
            Option<&crate::common::game::assets::components::Sound>,
        ),
        Without<Camera3d>,
    >,
) -> bool {
    let mut current = child;
    let mut depth = 0;
    while let Ok((_, _, parent_opt, _, _, _, _, _, _, _, _, _)) = query.get(current) {
        if let Some(parent_comp) = parent_opt {
            let parent_entity = parent_comp.parent();
            if parent_entity == parent {
                return true;
            }
            current = parent_entity;
        } else {
            break;
        }
        depth += 1;
        if depth > 1000 {
            break;
        }
    }
    false
}

pub(crate) fn perform_range_selection(
    entity: Entity,
    pool: &[Entity],
    selection: &mut ResMut<Selection>,
) {
    if pool.is_empty() {
        return;
    }
    let Some(target_idx) = pool.iter().position(|&e| e == entity) else {
        return;
    };
    let start_idx = if let Some(active) = selection.entity {
        pool.iter().position(|&e| e == active).unwrap_or(target_idx)
    } else {
        let mut found = None;
        for &selected in selection.entities.iter().rev() {
            if let Some(idx) = pool.iter().position(|&e| e == selected) {
                found = Some(idx);
                break;
            }
        }
        found.unwrap_or(target_idx)
    };

    let min_idx = start_idx.min(target_idx);
    let max_idx = start_idx.max(target_idx);

    selection.workspace_selected = false;
    selection.players_selected = false;
    selection.lighting_selected = false;
    selection.entities = pool[min_idx..=max_idx].to_vec();
    selection.entity = Some(entity);
}
