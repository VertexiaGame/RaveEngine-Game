use super::filter::is_managed_entity;
use crate::common::game::bricks::components::Brick;
use crate::studio::ui::tool_objects::ToolScene;
use bevy::prelude::*;
use bevy_egui::egui;
use std::collections::HashSet;

pub(crate) const EXPLORER_ROW_HEIGHT: f32 = 22.0;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RowIcon {
    Brick,
    Tool,
    Detector(bool),
    Image,
    Texture,
    Mesh,
    Sound,
    Script,
    LocalScript,
    ModuleScript,
}

#[derive(Clone, Copy)]
pub(crate) struct FlatRow {
    pub(crate) entity: Entity,
    pub(crate) depth: u32,
    pub(crate) has_children: bool,
    pub(crate) is_expanded: bool,
    pub(crate) icon: RowIcon,
    pub(crate) expand_t: f32,
    pub(crate) alpha: f32,
}

pub struct ExplorerRowCache {
    pub(crate) rows: Vec<FlatRow>,
    pub(crate) workspace_end: usize,
    pub(crate) players: Vec<Entity>,
    pub(crate) dirty: bool,
    pub(crate) animating: bool,
    pub(crate) scroll_to: Option<Entity>,
    pub(crate) last_scrolled_to: Option<Entity>,
}

impl Default for ExplorerRowCache {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            workspace_end: 0,
            players: Vec::new(),
            dirty: true,
            animating: false,
            scroll_to: None,
            last_scrolled_to: None,
        }
    }
}

pub(crate) fn build_explorer_rows(
    rows: &mut Vec<FlatRow>,
    expanded: &HashSet<Entity>,
    explorer_query: &Query<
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
    ctx: &egui::Context,
    scene: &ToolScene,
) -> usize {
    rows.clear();
    let mut workspace_end = None;
    for root in ordered_roots(explorer_query, scene) {
        if scene.is_starter_pack(root) {
            workspace_end = Some(rows.len());
            for (child, _) in ordered_children(root, explorer_query, scene) {
                push_node_recursive(child, 0, 1.0, explorer_query, rows, expanded, ctx, scene);
            }
        } else {
            push_node_recursive(root, 0, 1.0, explorer_query, rows, expanded, ctx, scene);
        }
    }
    workspace_end.unwrap_or(rows.len())
}

pub(crate) fn push_node_recursive(
    entity: Entity,
    depth: u32,
    parent_alpha: f32,
    explorer_query: &Query<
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
    rows: &mut Vec<FlatRow>,
    expanded: &HashSet<Entity>,
    ctx: &egui::Context,
    scene: &ToolScene,
) {
    let Ok((_, _, _, _, _, s_opt, l_opt, m_opt, image_opt, texture_opt, mesh_opt, sound_opt)) =
        explorer_query.get(entity)
    else {
        return;
    };
    let children = ordered_children(entity, explorer_query, scene);

    let icon = if scene.is_tool(entity) {
        RowIcon::Tool
    } else if let Ok(detector) = scene.detectors.get(entity) {
        RowIcon::Detector(detector.drag.is_some())
    } else if image_opt.is_some() {
        RowIcon::Image
    } else if texture_opt.is_some() {
        RowIcon::Texture
    } else if mesh_opt.is_some() {
        RowIcon::Mesh
    } else if sound_opt.is_some() {
        RowIcon::Sound
    } else if s_opt.is_some() {
        RowIcon::Script
    } else if l_opt.is_some() {
        RowIcon::LocalScript
    } else if m_opt.is_some() {
        RowIcon::ModuleScript
    } else {
        RowIcon::Brick
    };

    let has_children = !children.is_empty();
    let is_expanded = has_children && expanded.contains(&entity);
    let expand_t = if has_children {
        ctx.animate_bool_with_time(
            egui::Id::new(("explorer_expand", entity)),
            is_expanded,
            0.12,
        )
    } else {
        0.0
    };
    let alpha = parent_alpha;
    rows.push(FlatRow {
        entity,
        depth,
        has_children,
        is_expanded,
        icon,
        expand_t,
        alpha,
    });

    let should_show_children = is_expanded || expand_t > 0.02;
    if should_show_children {
        let child_parent_alpha = if has_children {
            parent_alpha * expand_t
        } else {
            parent_alpha
        };
        let effective_alpha = if is_expanded && child_parent_alpha < 0.01 {
            0.01
        } else {
            child_parent_alpha
        };
        for (child, _) in children {
            push_node_recursive(
                child,
                depth + 1,
                effective_alpha,
                explorer_query,
                rows,
                expanded,
                ctx,
                scene,
            );
        }
    }
}

fn ordered_roots(
    explorer_query: &Query<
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
) -> Vec<Entity> {
    let mut roots: Vec<_> = explorer_query
        .iter()
        .filter_map(|(entity, name, parent, ..)| {
            (is_managed_entity(entity, explorer_query, scene)
                && parent.is_none_or(|parent| {
                    !is_managed_entity(parent.parent(), explorer_query, scene)
                }))
            .then_some((entity, name.as_str()))
        })
        .collect();
    roots.sort_by_key(|&(entity, name)| {
        (
            scene.is_starter_pack(entity),
            name != "Baseplate",
            name,
            entity,
        )
    });
    roots.into_iter().map(|(entity, _)| entity).collect()
}

pub(crate) fn get_flat_ordered_entities(
    explorer_query: &Query<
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
) -> Vec<Entity> {
    let mut flat = Vec::new();
    for root in ordered_roots(explorer_query, scene) {
        traverse_node_recursive(root, explorer_query, &mut flat, scene);
    }
    flat
}

pub(crate) fn traverse_node_recursive(
    entity: Entity,
    explorer_query: &Query<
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
    flat: &mut Vec<Entity>,
    scene: &ToolScene,
) {
    flat.push(entity);
    for (child, _) in ordered_children(entity, explorer_query, scene) {
        traverse_node_recursive(child, explorer_query, flat, scene);
    }
}

fn ordered_children<'a>(
    entity: Entity,
    explorer_query: &'a Query<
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
) -> Vec<(Entity, &'a str)> {
    let mut children = Vec::new();
    if let Ok((_, _, _, Some(entities), ..)) = explorer_query.get(entity) {
        children.extend(entities.iter().filter_map(|child| {
            let (_, name, ..) = explorer_query.get(child).ok()?;
            is_managed_entity(child, explorer_query, scene).then_some((child, name.as_str()))
        }));
        children.sort_by_key(|&(_, name)| name);
    }
    children
}
