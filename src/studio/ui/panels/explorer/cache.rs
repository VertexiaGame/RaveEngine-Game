use crate::common::game::bricks::components::Brick;
use crate::studio::tools::Selection;
use crate::studio::ui::CopiedEntityBuffer;
use crate::studio::ui::HierarchyDraggedEntity;
use crate::studio::ui::panels::context_menu::draw_entity_context_menu;
use crate::studio::ui::resources::ActiveScriptEditor;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;
use std::collections::HashSet;
use super::filter::is_managed_entity;

pub(crate) const EXPLORER_ROW_HEIGHT: f32 = 20.0;

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum RowIcon {
    Brick,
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
    pub(crate) dirty: bool,
    pub(crate) scroll_to: Option<Entity>,
    pub(crate) last_scrolled_to: Option<Entity>,
}

impl Default for ExplorerRowCache {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            dirty: false,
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
) {
    rows.clear();
    let mut roots = Vec::new();
    for (
        entity,
        name,
        parent_opt,
        _,
        brick_opt,
        s_opt,
        l_opt,
        m_opt,
        image_opt,
        texture_opt,
        mesh_opt,
        sound_opt,
    ) in explorer_query
    {
        let is_managed = name.as_str() == "Baseplate"
            || brick_opt.is_some()
            || s_opt.is_some()
            || l_opt.is_some()
            || m_opt.is_some()
            || image_opt.is_some()
            || texture_opt.is_some()
            || mesh_opt.is_some()
            || sound_opt.is_some();
        if is_managed {
            let is_root = if let Some(parent_comp) = parent_opt {
                let parent = parent_comp.parent();
                if let Ok((
                    _,
                    p_name,
                    _,
                    _,
                    p_brick_opt,
                    ps_opt,
                    pl_opt,
                    pm_opt,
                    p_image_opt,
                    p_texture_opt,
                    p_mesh_opt,
                    p_sound_opt,
                )) = explorer_query.get(parent)
                {
                    !(p_name.as_str() == "Baseplate"
                        || p_brick_opt.is_some()
                        || ps_opt.is_some()
                        || pl_opt.is_some()
                        || pm_opt.is_some()
                        || p_image_opt.is_some()
                        || p_texture_opt.is_some()
                        || p_mesh_opt.is_some()
                        || p_sound_opt.is_some())
                } else {
                    true
                }
            } else {
                true
            };
            if is_root {
                roots.push((entity, name.as_str().to_string()));
            }
        }
    }

    roots.sort_by(|a, b| {
        if a.1 == "Baseplate" {
            std::cmp::Ordering::Less
        } else if b.1 == "Baseplate" {
            std::cmp::Ordering::Greater
        } else {
            a.1.cmp(&b.1)
        }
    });

    for (root_entity, _) in roots {
        push_node_recursive(root_entity, 0, 1.0, explorer_query, rows, expanded, ctx);
    }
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
) {
    let Ok((_, _, _, children_opt, _, s_opt, l_opt, m_opt, image_opt, texture_opt, mesh_opt, sound_opt)) =
        explorer_query.get(entity)
    else {
        return;
    };
    let mut children: Vec<Entity> = if let Some(children_comp) = children_opt {
        children_comp
            .iter()
            .filter(|&child| is_managed_entity(child, explorer_query))
            .collect()
    } else {
        Vec::new()
    };
    children.sort_by(|&a, &b| {
        let name_a = explorer_query
            .get(a)
            .map(|(_, n, _, _, _, _, _, _, _, _, _, _)| n.as_str())
            .unwrap_or("");
        let name_b = explorer_query
            .get(b)
            .map(|(_, n, _, _, _, _, _, _, _, _, _, _)| n.as_str())
            .unwrap_or("");
        name_a.cmp(name_b)
    });

    let icon = if image_opt.is_some() {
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
        for child in children {
            push_node_recursive(
                child,
                depth + 1,
                effective_alpha,
                explorer_query,
                rows,
                expanded,
                ctx,
            );
        }
    }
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
) -> Vec<Entity> {
    let mut flat = Vec::new();
    let mut roots = Vec::new();
    for (
        entity,
        name,
        parent_opt,
        _,
        brick_opt,
        s_opt,
        l_opt,
        m_opt,
        image_opt,
        texture_opt,
        mesh_opt,
        sound_opt,
    ) in explorer_query
    {
        let is_managed = name.as_str() == "Baseplate"
            || brick_opt.is_some()
            || s_opt.is_some()
            || l_opt.is_some()
            || m_opt.is_some()
            || image_opt.is_some()
            || texture_opt.is_some()
            || mesh_opt.is_some()
            || sound_opt.is_some();
        if is_managed {
            let is_root = if let Some(parent_comp) = parent_opt {
                let parent = parent_comp.parent();
                if let Ok((
                    _,
                    p_name,
                    _,
                    _,
                    p_brick_opt,
                    ps_opt,
                    pl_opt,
                    pm_opt,
                    p_image_opt,
                    p_texture_opt,
                    p_mesh_opt,
                    p_sound_opt,
                )) = explorer_query.get(parent)
                {
                    !(p_name.as_str() == "Baseplate"
                        || p_brick_opt.is_some()
                        || ps_opt.is_some()
                        || pl_opt.is_some()
                        || pm_opt.is_some()
                        || p_image_opt.is_some()
                        || p_texture_opt.is_some()
                        || p_mesh_opt.is_some()
                        || p_sound_opt.is_some())
                } else {
                    true
                }
            } else {
                true
            };
            if is_root {
                roots.push((entity, name.as_str().to_string()));
            }
        }
    }

    roots.sort_by(|a, b| {
        if a.1 == "Baseplate" {
            std::cmp::Ordering::Less
        } else if b.1 == "Baseplate" {
            std::cmp::Ordering::Greater
        } else {
            a.1.cmp(&b.1)
        }
    });

    for (root_entity, _) in roots {
        traverse_node_recursive(root_entity, explorer_query, &mut flat);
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
) {
    flat.push(entity);
    if let Ok((_, _, _, Some(children_comp), _, _, _, _, _, _, _, _)) = explorer_query.get(entity) {
        let mut sorted_children: Vec<Entity> = children_comp
            .iter()
            .filter(|&child| is_managed_entity(child, explorer_query))
            .collect();
        sorted_children.sort_by(|&a, &b| {
            let name_a = explorer_query
                .get(a)
                .map(|(_, n, _, _, _, _, _, _, _, _, _, _)| n.as_str())
                .unwrap_or("");
            let name_b = explorer_query
                .get(b)
                .map(|(_, n, _, _, _, _, _, _, _, _, _, _)| n.as_str())
                .unwrap_or("");
            name_a.cmp(name_b)
        });
        for child in sorted_children {
            traverse_node_recursive(child, explorer_query, flat);
        }
    }
}
