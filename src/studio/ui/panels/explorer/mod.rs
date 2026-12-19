pub(crate) mod cache;
pub(crate) mod filter;
pub(crate) mod rows;
use crate::common::game::bricks::components::Brick;
use crate::studio::tools::Selection;
use crate::studio::ui::CopiedEntityBuffer;
use crate::studio::ui::HierarchyDraggedEntity;
use crate::studio::ui::resources::ActiveScriptEditor;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;
use cache::EXPLORER_ROW_HEIGHT;
pub use cache::ExplorerRowCache;
use cache::build_explorer_rows;
use filter::is_managed_entity;
use rows::draw_player_node;
use rows::explorerlabel;
use rows::render_flat_row;
use std::collections::HashSet;

pub fn draw_explorer(
    ui: &mut egui::Ui,
    commands: &mut Commands,
    selection: &mut ResMut<Selection>,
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
                    ExtendedMaterial<
                        StandardMaterial,
                        crate::common::game::bricks::studs::ShadowOpacityExtension,
                    >,
                >,
            >,
            Option<
                &MeshMaterial3d<
                    ExtendedMaterial<
                        StandardMaterial,
                        crate::common::game::bricks::studs::StudsExtension,
                    >,
                >,
            >,
            Option<&mut crate::common::game::bricks::components::BrickPhysics>,
        ),
        Without<Camera3d>,
    >,
    copiedbuffer: &mut CopiedEntityBuffer,
    dragged_entity: &mut ResMut<HierarchyDraggedEntity>,
    history: &mut ResMut<crate::studio::tools::UndoRedoHistory>,
    active_editor: &mut ResMut<ActiveScriptEditor>,
    workspace_tex: egui::TextureId,
    brick_tex: egui::TextureId,
    players_tex: egui::TextureId,
    lighting_tex: egui::TextureId,
    script_tex: egui::TextureId,
    localscript_tex: egui::TextureId,
    modulescript_tex: egui::TextureId,
    image_tex: egui::TextureId,
    mesh_tex: egui::TextureId,
    texture_tex: egui::TextureId,
    sound_tex: egui::TextureId,
    studs_query: &Query<&crate::common::game::bricks::components::BrickStuds>,
    brick_colors: &Query<&mut crate::common::game::bricks::components::BrickColor>,
    brick_materials: &Query<&crate::common::game::bricks::components::BrickMaterial>,
    mesh_assets: &Query<&crate::common::game::assets::components::Mesh>,
    texture_assets: &Query<&crate::common::game::assets::components::Texture>,
    sound_assets: &Query<&crate::common::game::assets::components::Sound>,
    spawn_locations: &Query<&crate::common::game::bricks::components::SpawnLocation>,
    explorer_cache: &mut ExplorerRowCache,
    expanded: &mut HashSet<Entity>,
    count: &mut crate::common::game::bricks::data::BrickSpawnerCount,
    studs_enabled: bool,
    is_logged_in: bool,
) {
    if explorer_cache.dirty {
        let mut players: Vec<_> = explorer_query
            .iter()
            .filter_map(|(entity, name, ..)| {
                let name = name.as_str();
                (name == "Player" || name.starts_with("Player_")).then_some((entity, name))
            })
            .collect();
        players.sort_by_key(|&(_, name)| name);
        explorer_cache.players.clear();
        explorer_cache
            .players
            .extend(players.into_iter().map(|(entity, _)| entity));
    }

    let update_rows = |explorer_cache: &mut ExplorerRowCache, expanded: &HashSet<Entity>| {
        build_explorer_rows(&mut explorer_cache.rows, expanded, explorer_query, ui.ctx());
        explorer_cache.dirty = false;
        explorer_cache.animating = explorer_cache.rows.iter().any(|r| {
            (r.expand_t > 0.02 && r.expand_t < 0.98) || (r.alpha > 0.02 && r.alpha < 0.98)
        });
        if explorer_cache.animating {
            ui.ctx().request_repaint();
        }
    };
    if explorer_cache.dirty || explorer_cache.animating {
        update_rows(explorer_cache, expanded);
    }

    let workspace_id = ui.make_persistent_id("workspace_collapsing_header");
    let mut workspace_state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        workspace_id,
        true,
    );
    if ui
        .data_mut(|d| d.remove_temp::<bool>(workspace_id.with("should_toggle")))
        .unwrap_or(false)
    {
        let open = workspace_state.is_open();
        workspace_state.set_open(!open);
        workspace_state.store(ui.ctx());
    }

    let players_id = ui.make_persistent_id("players_collapsing_header");
    let mut players_state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        players_id,
        true,
    );
    if ui
        .data_mut(|d| d.remove_temp::<bool>(players_id.with("should_toggle")))
        .unwrap_or(false)
    {
        let open = players_state.is_open();
        players_state.set_open(!open);
        players_state.store(ui.ctx());
    }

    let lighting_id = ui.make_persistent_id("lighting_collapsing_header");
    let mut lighting_state = egui::collapsing_header::CollapsingState::load_with_default_open(
        ui.ctx(),
        lighting_id,
        true,
    );
    if ui
        .data_mut(|d| d.remove_temp::<bool>(lighting_id.with("should_toggle")))
        .unwrap_or(false)
    {
        let open = lighting_state.is_open();
        lighting_state.set_open(!open);
        lighting_state.store(ui.ctx());
    }

    if selection.is_changed() {
        if let Some(entity) = selection.entity {
            if explorer_cache.last_scrolled_to != Some(entity) {
                explorer_cache.scroll_to = Some(entity);
            }
        }
    }

    let mut scroll_to_row = None;
    if let Some(target) = explorer_cache.scroll_to.take() {
        let mut current = target;
        let mut expanded_any = false;
        for _ in 0..1000 {
            let parent_entity = explorer_query.get(current).ok().and_then(
                |(_, _, parent_opt, _, _, _, _, _, _, _, _, _)| parent_opt.map(|co| co.parent()),
            );
            let Some(parent) = parent_entity else {
                break;
            };
            if parent == current {
                break;
            }
            if is_managed_entity(parent, explorer_query) && !expanded.contains(&parent) {
                expanded.insert(parent);
                expanded_any = true;
            }
            current = parent;
        }
        if expanded_any {
            update_rows(explorer_cache, expanded);
        }
        if let Some(index) = explorer_cache
            .rows
            .iter()
            .position(|row| row.entity == target)
        {
            workspace_state.set_open(true);
            workspace_state.store(ui.ctx());
            scroll_to_row = Some(index);
            explorer_cache.last_scrolled_to = Some(target);
        }
    }

    let workspace_res = workspace_state.show_header(ui, |ui| {
        let label_res = explorerlabel(
            ui,
            selection.workspace_selected,
            "Workspace",
            Some(workspace_tex),
            false,
        );
        if label_res.clicked() {
            selection.entity = None;
            selection.entities.clear();
            selection.workspace_selected = true;
            selection.players_selected = false;
            selection.lighting_selected = false;
        }
        if label_res.double_clicked() {
            ui.data_mut(|d| d.insert_temp(workspace_id.with("should_toggle"), true));
        }
    });

    let players_section_height = 28.0 + explorer_cache.players.len() as f32 * EXPLORER_ROW_HEIGHT;

    let mut row_hovered = false;
    let body_res = workspace_res.body(|ui| {
        if !explorer_cache.rows.is_empty() {
            let fixed_height = if players_state.is_open() {
                players_section_height
            } else {
                28.0
            } + 28.0
                + 12.0;
            let rows_height = (ui.available_height() - fixed_height).max(0.0);
            if rows_height > EXPLORER_ROW_HEIGHT {
                egui::ScrollArea::vertical()
                    .id_salt("explorer_workspace_rows")
                    .auto_shrink([false, true])
                    .max_height(rows_height)
                    .show_rows(
                        ui,
                        EXPLORER_ROW_HEIGHT,
                        explorer_cache.rows.len(),
                        |ui, row_range| {
                            if let Some(scroll_row) = scroll_to_row {
                                let row_pitch = EXPLORER_ROW_HEIGHT + ui.spacing().item_spacing.y;
                                let row_top = ui.max_rect().top()
                                    + (scroll_row as f32 - row_range.start as f32) * row_pitch;
                                ui.scroll_to_rect(
                                    egui::Rect::from_min_size(
                                        egui::pos2(ui.max_rect().left(), row_top),
                                        egui::vec2(1.0, EXPLORER_ROW_HEIGHT),
                                    ),
                                    None,
                                );
                            }
                            for i in row_range {
                                let row = explorer_cache.rows[i];
                                row_hovered |= render_flat_row(
                                    ui,
                                    row,
                                    explorer_cache,
                                    expanded,
                                    commands,
                                    selection,
                                    explorer_query,
                                    entities_query,
                                    copiedbuffer,
                                    dragged_entity,
                                    history,
                                    active_editor,
                                    studs_query,
                                    brick_colors,
                                    brick_materials,
                                    mesh_assets,
                                    texture_assets,
                                    sound_assets,
                                    spawn_locations,
                                    brick_tex,
                                    script_tex,
                                    localscript_tex,
                                    modulescript_tex,
                                    image_tex,
                                    mesh_tex,
                                    texture_tex,
                                    sound_tex,
                                    count,
                                    studs_enabled,
                                    is_logged_in,
                                );
                            }
                        },
                    );
            } else {
                for i in 0..explorer_cache.rows.len() {
                    if ui.next_widget_position().y >= ui.clip_rect().bottom() {
                        let spacing = ui.spacing().item_spacing.y;
                        let rows = (explorer_cache.rows.len() - i) as f32;
                        let height = rows * EXPLORER_ROW_HEIGHT + (rows - 1.0) * spacing;
                        ui.allocate_space(egui::vec2(ui.available_width(), height));
                        break;
                    }
                    let row = explorer_cache.rows[i];
                    row_hovered |= render_flat_row(
                        ui,
                        row,
                        explorer_cache,
                        expanded,
                        commands,
                        selection,
                        explorer_query,
                        entities_query,
                        copiedbuffer,
                        dragged_entity,
                        history,
                        active_editor,
                        studs_query,
                        brick_colors,
                        brick_materials,
                        mesh_assets,
                        texture_assets,
                        sound_assets,
                        spawn_locations,
                        brick_tex,
                        script_tex,
                        localscript_tex,
                        modulescript_tex,
                        image_tex,
                        mesh_tex,
                        texture_tex,
                        sound_tex,
                        count,
                        studs_enabled,
                        is_logged_in,
                    );
                }
            }
        }
    });

    let header_res = body_res.0;

    if dragged_entity.entity.is_some() && header_res.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    let players_res = players_state.show_header(ui, |ui| {
        let label_res = explorerlabel(
            ui,
            selection.players_selected,
            "Players",
            Some(players_tex),
            false,
        );
        if label_res.clicked() {
            selection.entity = None;
            selection.entities.clear();
            selection.workspace_selected = false;
            selection.players_selected = true;
            selection.lighting_selected = false;
        }
        if label_res.double_clicked() {
            ui.data_mut(|d| d.insert_temp(players_id.with("should_toggle"), true));
        }
    });

    players_res.body(|ui| {
        for &child in &explorer_cache.players {
            draw_player_node(ui, child, selection, explorer_query, players_tex);
        }
    });

    let lighting_res = lighting_state.show_header(ui, |ui| {
        let label_res = explorerlabel(
            ui,
            selection.lighting_selected,
            "Lighting",
            Some(lighting_tex),
            false,
        );
        if label_res.clicked() {
            selection.entity = None;
            selection.entities.clear();
            selection.workspace_selected = false;
            selection.players_selected = false;
            selection.lighting_selected = true;
        }
        if label_res.double_clicked() {
            ui.data_mut(|d| d.insert_temp(lighting_id.with("should_toggle"), true));
        }
    });

    lighting_res.body(|_| {});

    if ui.input(|i| i.pointer.any_released()) {
        if let Some(dragged) = dragged_entity.entity {
            let released_in_panel = ui
                .input(|i| i.pointer.latest_pos())
                .is_some_and(|p| ui.max_rect().contains(p));
            if released_in_panel && !row_hovered {
                let old_parent = explorer_query.get(dragged).ok().and_then(
                    |(_, _, child_of_opt, _, _, _, _, _, _, _, _, _)| {
                        child_of_opt.map(|co| co.parent())
                    },
                );
                let (old_transform, new_transform) = match entities_query.get(dragged) {
                    Ok((_, old_t, _, _, _, _, _, child_global, _, _, _, _)) => (
                        *old_t,
                        Transform {
                            translation: child_global.translation(),
                            rotation: child_global.rotation(),
                            scale: child_global.scale(),
                        },
                    ),
                    Err(_) => (Transform::IDENTITY, Transform::IDENTITY),
                };

                if let Ok(mut d_cmd) = commands.get_entity(dragged) {
                    if entities_query.get(dragged).is_ok() {
                        d_cmd.insert(new_transform);
                    }
                    d_cmd.remove::<ChildOf>();
                }

                history.push_command(crate::studio::tools::UndoCommand::ParentChange {
                    entity: dragged,
                    old_parent,
                    new_parent: None,
                    old_transform,
                    new_transform,
                });
            }
        }
        dragged_entity.entity = None;
    }
}
