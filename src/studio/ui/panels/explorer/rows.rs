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
use super::cache::EXPLORER_ROW_HEIGHT;
use super::cache::ExplorerRowCache;
use super::cache::FlatRow;
use super::cache::RowIcon;
use super::cache::get_flat_ordered_entities;
use super::filter::is_descendant;
use super::filter::perform_range_selection;

pub(crate) fn render_flat_row(
    ui: &mut egui::Ui,
    row: FlatRow,
    cache: &mut ExplorerRowCache,
    expanded: &mut HashSet<Entity>,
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
    studs_query: &Query<&crate::common::game::bricks::components::BrickStuds>,
    brick_colors: &Query<&mut crate::common::game::bricks::components::BrickColor>,
    brick_materials: &Query<&crate::common::game::bricks::components::BrickMaterial>,
    mesh_assets: &Query<&crate::common::game::assets::components::Mesh>,
    texture_assets: &Query<&crate::common::game::assets::components::Texture>,
    sound_assets: &Query<&crate::common::game::assets::components::Sound>,
    spawn_locations: &Query<&crate::common::game::bricks::components::SpawnLocation>,
    brick_tex: egui::TextureId,
    script_tex: egui::TextureId,
    localscript_tex: egui::TextureId,
    modulescript_tex: egui::TextureId,
    image_tex: egui::TextureId,
    mesh_tex: egui::TextureId,
    texture_tex: egui::TextureId,
    sound_tex: egui::TextureId,
) -> bool {
    let Ok((_, name, _, _, _, s_opt, l_opt, _m_opt, _, _, _, _)) = explorer_query.get(row.entity)
    else {
        return false;
    };
    let name_str = name.as_str();

    let is_selected = selection.entities.contains(&row.entity);

    let icon_tex = match row.icon {
        RowIcon::Script => script_tex,
        RowIcon::LocalScript => localscript_tex,
        RowIcon::ModuleScript => modulescript_tex,
        RowIcon::Brick => brick_tex,
        RowIcon::Image => image_tex,
        RowIcon::Texture => texture_tex,
        RowIcon::Mesh => mesh_tex,
        RowIcon::Sound => sound_tex,
    };

    let is_script_disabled = if let Some(ref s) = s_opt {
        !s.enabled
    } else if let Some(ref l) = l_opt {
        !l.enabled
    } else {
        false
    };

    let text_color = if is_script_disabled {
        if is_selected {
            egui::Color32::from_rgb(100, 100, 100)
        } else {
            egui::Color32::from_rgb(150, 150, 150)
        }
    } else if is_selected {
        egui::Color32::from_rgb(0, 0, 0)
    } else {
        egui::Color32::from_rgb(60, 60, 60)
    };
    let row_alpha = row.alpha.clamp(0.0, 1.0);
    let expand_t = row.expand_t.clamp(0.0, 1.0);
    let faded_text_color = egui::Color32::from_rgba_unmultiplied(
        text_color.r(),
        text_color.g(),
        text_color.b(),
        (text_color.a() as f32 * row_alpha) as u8,
    );

    let (_, response) = ui
        .push_id(row.entity, |ui| {
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), EXPLORER_ROW_HEIGHT),
                egui::Sense::click_and_drag(),
            );

            let hovered = response.hovered();
            let bg_alpha = (255.0 * row_alpha.min(1.0)) as u8;
            if is_selected {
                ui.painter().rect_filled(
                    rect,
                    2.0,
                    egui::Color32::from_rgba_unmultiplied(204, 232, 255, bg_alpha),
                );
                ui.painter().rect_stroke(
                    rect,
                    2.0,
                    egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(153, 209, 255, bg_alpha)),
                    egui::StrokeKind::Inside,
                );
            } else if hovered {
                ui.painter().rect_filled(
                    rect,
                    2.0,
                    egui::Color32::from_rgba_unmultiplied(224, 238, 249, bg_alpha),
                );
                ui.painter().rect_stroke(
                    rect,
                    2.0,
                    egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(190, 220, 240, bg_alpha)),
                    egui::StrokeKind::Inside,
                );
            }

            let row_text_color = if !is_script_disabled && hovered {
                egui::Color32::from_rgba_unmultiplied(
                    20,
                    20,
                    20,
                    (255.0 * row_alpha) as u8,
                )
            } else {
                faded_text_color
            };

            ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                ui.with_layout(
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        let slide_offset = (1.0 - row_alpha) * 6.0;
                        let indent = row.depth as f32 * 12.0 - slide_offset;
                        if indent > 0.0 {
                            ui.add_space(indent);
                        } else if indent < 0.0 {
                            ui.add_space(0.0);
                        } else {
                            ui.add_space(row.depth as f32 * 12.0);
                        }

                        if row.has_children {
                            let (arrow_rect, arrow_res) =
                                ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::click());
                            let center = arrow_rect.center();
                            let r = 3.5_f32;
                            let angle = expand_t * std::f32::consts::FRAC_PI_2;
                            let cos_a = angle.cos();
                            let sin_a = angle.sin();
                            let base = [
                                egui::vec2(-r * 0.6, -r),
                                egui::vec2(-r * 0.6, r),
                                egui::vec2(r * 0.7, 0.0),
                            ];
                            let points: Vec<egui::Pos2> = base
                                .iter()
                                .map(|p| {
                                    let rot_x = p.x * cos_a - p.y * sin_a;
                                    let rot_y = p.x * sin_a + p.y * cos_a;
                                    egui::pos2(center.x + rot_x, center.y + rot_y)
                                })
                                .collect();
                            let arrow_color = egui::Color32::from_rgba_unmultiplied(
                                110, 110, 110,
                                (255.0 * row_alpha) as u8,
                            );
                            ui.painter().add(egui::Shape::convex_polygon(
                                points,
                                arrow_color,
                                egui::Stroke::NONE,
                            ));
                            if arrow_res.clicked() {
                                if row.is_expanded {
                                    expanded.remove(&row.entity);
                                } else {
                                    expanded.insert(row.entity);
                                }
                                cache.dirty = true;
                            }
                        } else {
                            ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                        }
                        ui.add_space(4.0);
                        let mut img = egui::Image::new((icon_tex, egui::vec2(16.0, 16.0)));
                        if is_script_disabled {
                            let a = (128.0 * row_alpha) as u8;
                            img = img.tint(egui::Color32::from_rgba_unmultiplied(
                                255, 255, 255, a,
                            ));
                        } else if row_alpha < 0.99 {
                            let a = (255.0 * row_alpha) as u8;
                            img = img.tint(egui::Color32::from_rgba_unmultiplied(255, 255, 255, a));
                        }
                        ui.add(img);
                        ui.add_space(4.0);
                        let mut text_element = egui::RichText::new(name_str)
                            .color(row_text_color)
                            .size(13.5);
                        if is_script_disabled {
                            text_element = text_element.strikethrough();
                        }
                        if row_alpha < 0.99 {
                        }
                        ui.add(egui::Label::new(text_element).selectable(false));
                    },
                );
            });

            (rect, response)
        })
        .inner;

    if response.clicked() {
        let ctrl_held = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
        let shift_held = ui.input(|i| i.modifiers.shift);
        if ctrl_held {
            selection.workspace_selected = false;
            selection.players_selected = false;
            selection.lighting_selected = false;
            if selection.entities.contains(&row.entity) {
                selection.entities.retain(|&e| e != row.entity);
                if selection.entity == Some(row.entity) {
                    selection.entity = selection.entities.last().copied();
                }
            } else {
                selection.entities.push(row.entity);
                selection.entity = Some(row.entity);
            }
        } else if shift_held {
            let pool = get_flat_ordered_entities(explorer_query);
            perform_range_selection(row.entity, &pool, selection);
        } else {
            selection.entity = Some(row.entity);
            selection.entities = vec![row.entity];
            selection.workspace_selected = false;
            selection.players_selected = false;
            selection.lighting_selected = false;
        }
    }

    if response.double_clicked() {
        let mut is_script = false;
        if let Ok((_, _, _, _, _, s, l, m, _, _, _, _)) = explorer_query.get(row.entity) {
            if s.is_some() || l.is_some() || m.is_some() {
                is_script = true;
            }
        }
        if is_script {
            if !active_editor.open_entities.contains(&row.entity) {
                active_editor.open_entities.push(row.entity);
            }
            active_editor.entity = Some(row.entity);
        } else if row.has_children {
            if row.is_expanded {
                expanded.remove(&row.entity);
            } else {
                expanded.insert(row.entity);
            }
            cache.dirty = true;
        }
    }

    response.context_menu(|ui| {
        draw_entity_context_menu(
            ui,
            row.entity,
            commands,
            selection,
            copiedbuffer,
            entities_query,
            history,
            studs_query,
            brick_colors,
            brick_materials,
            mesh_assets,
            texture_assets,
            sound_assets,
            spawn_locations,
        );
    });

    if response.drag_started() {
        dragged_entity.entity = Some(row.entity);
    }

    if let Some(dragged) = dragged_entity.entity {
        if dragged != row.entity && !is_descendant(row.entity, dragged, explorer_query) {
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            if ui.input(|i| i.pointer.any_released()) && response.hovered() {
                let old_parent = explorer_query.get(dragged).ok().and_then(
                    |(_, _, child_of_opt, _, _, _, _, _, _, _, _, _)| {
                        child_of_opt.map(|co| co.parent())
                    },
                );
                let (old_transform, new_transform) = if let (
                    Ok((_, _, _, _, _, _, _, parent_global, _, _, _, _)),
                    Ok((_, old_t, _, _, _, _, _, child_global, _, _, _, _)),
                ) =
                    (entities_query.get(row.entity), entities_query.get(dragged))
                {
                    let parent_rotation = parent_global.rotation();
                    let parent_translation = parent_global.translation();

                    let child_scale = child_global.scale();
                    let child_rotation = child_global.rotation();
                    let child_translation = child_global.translation();

                    let local_scale = child_scale;
                    let local_rotation = parent_rotation.inverse() * child_rotation;
                    let local_translation = parent_rotation
                        .inverse()
                        .mul_vec3(child_translation - parent_translation);

                    (
                        *old_t,
                        Transform {
                            translation: local_translation,
                            rotation: local_rotation,
                            scale: local_scale,
                        },
                    )
                } else {
                    (Transform::IDENTITY, Transform::IDENTITY)
                };

                if let Ok(mut d_cmd) = commands.get_entity(dragged) {
                    if entities_query.get(dragged).is_ok() {
                        d_cmd.insert(new_transform);
                    }
                    d_cmd.remove::<ChildOf>();
                }
                if let Ok(mut p_cmd) = commands.get_entity(row.entity) {
                    p_cmd.add_child(dragged);
                }

                history.push_command(crate::studio::tools::UndoCommand::ParentChange {
                    entity: dragged,
                    old_parent,
                    new_parent: Some(row.entity),
                    old_transform,
                    new_transform,
                });
                dragged_entity.entity = None;
            }
        }
    }

    response.hovered()
}

pub(crate) fn draw_player_node(
    ui: &mut egui::Ui,
    entity: Entity,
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
    players_tex: egui::TextureId,
) {
    let Ok((_, name, _, _, _, _, _, _, _, _, _, _)) = explorer_query.get(entity) else {
        return;
    };
    let name_str = name.as_str().to_string();
    let is_selected = selection.entities.contains(&entity);

    let id = egui::Id::new(entity);
    let label_res = ui
        .horizontal(|ui| {
            ui.add_space(12.0);
            ui.push_id(id, |ui| {
                explorerlabel(ui, is_selected, &name_str, Some(players_tex), false)
            })
            .inner
        })
        .inner;

    if label_res.clicked() {
        let ctrl_held = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
        let shift_held = ui.input(|i| i.modifiers.shift);
        if ctrl_held {
            selection.workspace_selected = false;
            selection.players_selected = false;
            selection.lighting_selected = false;
            if selection.entities.contains(&entity) {
                selection.entities.retain(|&e| e != entity);
                if selection.entity == Some(entity) {
                    selection.entity = selection.entities.last().copied();
                }
            } else {
                selection.entities.push(entity);
                selection.entity = Some(entity);
            }
        } else if shift_held {
            let mut sorted_players = Vec::new();
            for (player_entity, name, _, _, _, _, _, _, _, _, _, _) in explorer_query {
                let name_str = name.as_str();
                if name_str == "Player" || name_str.starts_with("Player_") {
                    sorted_players.push(player_entity);
                }
            }
            sorted_players.sort_by(|&a, &b| {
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
            perform_range_selection(entity, &sorted_players, selection);
        } else {
            selection.entity = Some(entity);
            selection.entities = vec![entity];
            selection.workspace_selected = false;
            selection.players_selected = true;
            selection.lighting_selected = false;
        }
    }
}

pub(crate) fn explorerlabel(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    icon: Option<egui::TextureId>,
    disabled: bool,
) -> egui::Response {
    let size = egui::vec2(ui.available_width(), 20.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());

    if !ui.is_rect_visible(rect) {
        return response;
    }

    if selected {
        ui.painter()
            .rect_filled(rect, 2.0, egui::Color32::from_rgb(204, 232, 255));
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(153, 209, 255)),
            egui::StrokeKind::Inside,
        );
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, 2.0, egui::Color32::from_rgb(224, 238, 249));
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.0, egui::Color32::from_rgb(190, 220, 240)),
            egui::StrokeKind::Inside,
        );
    }

    let text_color = if disabled {
        if selected {
            egui::Color32::from_rgb(100, 100, 100)
        } else {
            egui::Color32::from_rgb(150, 150, 150)
        }
    } else if selected {
        egui::Color32::from_rgb(0, 0, 0)
    } else if response.hovered() {
        egui::Color32::from_rgb(20, 20, 20)
    } else {
        egui::Color32::from_rgb(60, 60, 60)
    };

    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            if let Some(tex_id) = icon {
                let mut img = egui::Image::new((tex_id, egui::vec2(16.0, 16.0)));
                if disabled {
                    img = img.tint(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 128));
                }
                ui.add(img);
                ui.add_space(4.0);
            }
            let mut text_element = egui::RichText::new(label).color(text_color).size(13.5);
            if disabled {
                text_element = text_element.strikethrough();
            }
            ui.add(egui::Label::new(text_element).selectable(false));
        });
    });

    response
}
