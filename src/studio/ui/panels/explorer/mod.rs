pub(crate) mod cache;
pub(crate) mod filter;
pub(crate) mod rows;
use crate::common::game::bricks::components::Brick;
use crate::studio::tools::Selection;
use crate::studio::ui::CopiedEntityBuffer;
use crate::studio::ui::HierarchyDraggedEntity;
use crate::studio::ui::assets::StudioTextures;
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

pub(in crate::studio::ui) fn draw_explorer(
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
    tool_scene: &crate::studio::ui::tool_objects::ToolScene,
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
    icons: &StudioTextures,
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
    edits: &mut MessageWriter<crate::studio::tools::StudioEditAction>,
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
        explorer_cache.workspace_end = build_explorer_rows(
            &mut explorer_cache.rows,
            expanded,
            explorer_query,
            ui.ctx(),
            tool_scene,
        );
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

    let mut workspace_state = service_state(ui, "workspace_collapsing_header");
    let mut starter_pack_state = service_state(ui, "starter_pack_collapsing_header");
    let players_state = service_state(ui, "players_collapsing_header");
    let lighting_state = service_state(ui, "lighting_collapsing_header");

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
            if is_managed_entity(parent, explorer_query, tool_scene)
                && !tool_scene.is_starter_pack(parent)
                && !expanded.contains(&parent)
            {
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
            let service =
                if tool_scene.in_starter_pack(target) || tool_scene.is_starter_pack(target) {
                    &mut starter_pack_state
                } else {
                    &mut workspace_state
                };
            service.set_open(true);
            service.store(ui.ctx());
            scroll_to_row = Some(index);
            explorer_cache.last_scrolled_to = Some(target);
        }
    }

    let workspace_end = explorer_cache.workspace_end;
    let rows_len = explorer_cache.rows.len();
    let workspace_id = workspace_state.id();
    let workspace_res = workspace_state.show_header(ui, |ui| {
        let response = service_label(
            ui,
            workspace_id,
            selection.workspace_selected,
            "Workspace",
            icons.workspace_tex,
        );
        response.context_menu(|ui| {
            super::context_menu::insert_from_menu(
                ui,
                commands,
                history,
                selection,
                super::context_menu::AddParent::Workspace,
                None,
                &GlobalTransform::IDENTITY,
                crate::common::game::bricks::components::BrickShape::Block,
                count,
                studs_enabled,
                is_logged_in,
                icons,
            );
        });
        if response.clicked() {
            *selection.as_mut() = Selection {
                workspace_selected: true,
                ..Default::default()
            };
        }
        response.contains_pointer()
    });
    let starter_pack = tool_scene.starter_pack();
    let starter_pack_open = starter_pack_state.is_open();

    let players_section_height = 28.0 + explorer_cache.players.len() as f32 * EXPLORER_ROW_HEIGHT;

    let mut row_hovered = false;
    let mut render_rows =
        |ui: &mut egui::Ui,
         range: std::ops::Range<usize>,
         commands: &mut Commands,
         selection: &mut ResMut<Selection>,
         history: &mut ResMut<crate::studio::tools::UndoRedoHistory>,
         count: &mut crate::common::game::bricks::data::BrickSpawnerCount| {
            for i in range {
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
                    icons,
                    count,
                    studs_enabled,
                    is_logged_in,
                    tool_scene,
                    edits,
                );
            }
        };
    let show_rows =
        |ui: &mut egui::Ui,
         id,
         range: std::ops::Range<usize>,
         height,
         render: &mut dyn FnMut(&mut egui::Ui, std::ops::Range<usize>)| {
            if range.is_empty() {
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, true])
                .max_height(height)
                .show_rows(ui, EXPLORER_ROW_HEIGHT, range.len(), |ui, visible| {
                    if let Some(scroll) = scroll_to_row.filter(|index| range.contains(index)) {
                        let pitch = EXPLORER_ROW_HEIGHT + ui.spacing().item_spacing.y;
                        let top = ui.max_rect().top()
                            + (scroll as f32 - (range.start + visible.start) as f32) * pitch;
                        ui.scroll_to_rect(
                            egui::Rect::from_min_size(
                                egui::pos2(ui.max_rect().left(), top),
                                egui::vec2(1.0, EXPLORER_ROW_HEIGHT),
                            ),
                            None,
                        );
                    }
                    render(ui, range.start + visible.start..range.start + visible.end);
                });
        };
    let workspace_drop = workspace_res
        .body(|ui| {
            let players_height = if players_state.is_open() {
                players_section_height
            } else {
                28.0
            };
            let pack_rows = if starter_pack_open {
                (rows_len - workspace_end).min(4) + 1
            } else {
                1
            };
            let pack_height =
                pack_rows as f32 * (EXPLORER_ROW_HEIGHT + ui.spacing().item_spacing.y);
            let height = (ui.available_height() - players_height - pack_height - 40.0)
                .max(EXPLORER_ROW_HEIGHT);
            show_rows(
                ui,
                "explorer_workspace_rows",
                0..workspace_end,
                height,
                &mut |ui, range| render_rows(ui, range, commands, selection, history, count),
            );
        })
        .1
        .inner;
    let mut starter_pack_hovered = false;
    if let Some(pack) = starter_pack {
        let id = starter_pack_state.id();
        let header = starter_pack_state.show_header(ui, |ui| {
            let response = service_label(
                ui,
                id,
                selection.entities.contains(&pack),
                "StarterPack",
                icons.starter_pack_tex,
            );
            response.context_menu(|ui| {
                super::context_menu::insert_from_menu(
                    ui,
                    commands,
                    history,
                    selection,
                    super::context_menu::AddParent::StarterPack,
                    Some(pack),
                    &GlobalTransform::IDENTITY,
                    crate::common::game::bricks::components::BrickShape::Block,
                    count,
                    studs_enabled,
                    is_logged_in,
                    icons,
                );
            });
            if response.clicked() {
                selection.replace_entities(vec![pack]);
            }
            response.contains_pointer()
        });
        starter_pack_hovered = header
            .body(|ui| {
                show_rows(
                    ui,
                    "explorer_starter_pack_rows",
                    workspace_end..rows_len,
                    4.0 * (EXPLORER_ROW_HEIGHT + ui.spacing().item_spacing.y),
                    &mut |ui, range| render_rows(ui, range, commands, selection, history, count),
                );
            })
            .1
            .inner;
    }

    let players_id = players_state.id();
    players_state
        .show_header(ui, |ui| {
            let response = service_label(
                ui,
                players_id,
                selection.players_selected,
                "Players",
                icons.players_tex,
            );
            response.context_menu(|ui| {
                super::context_menu::insert_from_menu(
                    ui,
                    commands,
                    history,
                    selection,
                    super::context_menu::AddParent::OtherService,
                    None,
                    &GlobalTransform::IDENTITY,
                    crate::common::game::bricks::components::BrickShape::Block,
                    count,
                    studs_enabled,
                    is_logged_in,
                    icons,
                );
            });
            if response.clicked() {
                *selection.as_mut() = Selection {
                    players_selected: true,
                    ..Default::default()
                };
            }
        })
        .body(|ui| {
            for &child in &explorer_cache.players {
                draw_player_node(ui, child, selection, explorer_query, icons.players_tex);
            }
        });

    let lighting_id = lighting_state.id();
    lighting_state
        .show_header(ui, |ui| {
            let response = service_label(
                ui,
                lighting_id,
                selection.lighting_selected,
                "Lighting",
                icons.lighting_tex,
            );
            response.context_menu(|ui| {
                super::context_menu::insert_from_menu(
                    ui,
                    commands,
                    history,
                    selection,
                    super::context_menu::AddParent::OtherService,
                    None,
                    &GlobalTransform::IDENTITY,
                    crate::common::game::bricks::components::BrickShape::Block,
                    count,
                    studs_enabled,
                    is_logged_in,
                    icons,
                );
            });
            if response.clicked() {
                *selection.as_mut() = Selection {
                    lighting_selected: true,
                    ..Default::default()
                };
            }
        })
        .body(|_| {});

    if ui.input(|i| i.pointer.any_released()) {
        if let Some(dragged) = dragged_entity.entity {
            let released_in_panel = ui
                .input(|i| i.pointer.latest_pos())
                .is_some_and(|p| ui.max_rect().contains(p));
            let parent =
                starter_pack.filter(|_| starter_pack_hovered && tool_scene.is_tool(dragged));
            if (parent.is_some()
                || workspace_drop
                || released_in_panel && !row_hovered && !starter_pack_hovered)
                && !tool_scene.is_starter_pack(dragged)
            {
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
                    if let Some(parent) = parent {
                        d_cmd.insert(ChildOf(parent));
                    } else {
                        d_cmd.remove::<ChildOf>();
                    }
                }

                history.push_command(crate::studio::tools::UndoCommand::ParentChange {
                    entity: dragged,
                    old_parent,
                    new_parent: parent,
                    old_transform,
                    new_transform,
                });
            }
        }
        dragged_entity.entity = None;
    }
}

fn service_state(ui: &egui::Ui, key: &str) -> egui::collapsing_header::CollapsingState {
    let id = ui.make_persistent_id(key);
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
    if ui
        .data_mut(|data| data.remove_temp::<bool>(id.with("should_toggle")))
        .unwrap_or(false)
    {
        state.set_open(!state.is_open());
        state.store(ui.ctx());
    }
    state
}

fn service_label(
    ui: &mut egui::Ui,
    id: egui::Id,
    selected: bool,
    label: &str,
    icon: egui::TextureId,
) -> egui::Response {
    let response = explorerlabel(ui, selected, label, Some(icon), false);
    if response.double_clicked() {
        ui.data_mut(|data| data.insert_temp(id.with("should_toggle"), true));
    }
    response
}
