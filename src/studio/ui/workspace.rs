use super::{
    EditorViewport, UiQueries, UiResources, UiStateResources, assets::StudioTextures, layout,
    panels,
};
use bevy_egui::egui;

pub(super) fn draw_docks(
    ctx: &egui::Context,
    layout: &mut layout::StudioLayout,
    ui_res: &mut UiResources,
    ui_state: &mut UiStateResources,
    queries: &mut UiQueries,
    icons: &StudioTextures,
    onboarding_active: bool,
    editor_viewport: &mut EditorViewport,
) -> layout::LayoutResult {
    #[allow(deprecated)]
    let workspace_rect = ctx.available_rect();
    let StudioTextures {
        workspace_tex,
        brick_tex,
        players_tex,
        lighting_tex,
        script_tex,
        localscript_tex,
        modulescript_tex,
        image_tex,
        mesh_tex,
        texture_tex,
        sound_tex,
        ..
    } = *icons;

    ui_res.explorer_cache.dirty |= !queries.explorer_changes.is_empty()
        || !queries.removed_names.is_empty()
        || !queries.removed_children.is_empty()
        || !queries.removed_child_of.is_empty()
        || !queries.removed_brick.is_empty()
        || !queries.removed_images.is_empty()
        || !queries.removed_textures.is_empty()
        || !queries.removed_meshes.is_empty()
        || !queries.removed_sounds.is_empty();

    let viewport_available = ui_state.active_editor.entity.is_none();
    let panel_layout = layout.show(
        ctx,
        workspace_rect,
        |kind| match kind {
            layout::PanelKind::Output => !onboarding_active,
            layout::PanelKind::Viewport => viewport_available,
            _ => true,
        },
        |kind, ui| {
            match kind {
                layout::PanelKind::Explorer => {
                    ui.add_enabled_ui(!onboarding_active, |ui| {
                        panels::draw_explorer(
                            ui,
                            &mut ui_res.commands,
                            &mut ui_state.selection,
                            &queries.explorer_query,
                            &queries.entities_query,
                            &mut ui_state.copiedbuffer,
                            &mut ui_state.dragged_entity,
                            &mut ui_res.history,
                            &mut ui_state.active_editor,
                            workspace_tex,
                            brick_tex,
                            players_tex,
                            lighting_tex,
                            script_tex,
                            localscript_tex,
                            modulescript_tex,
                            image_tex,
                            mesh_tex,
                            texture_tex,
                            sound_tex,
                            &queries.studs_query,
                            &ui_res.brick_colors,
                            &queries.brick_materials,
                            &queries.mesh_asset_query,
                            &queries.texture_asset_query,
                            &queries.sound_asset_query,
                            &queries.spawn_locations,
                            &mut ui_res.explorer_cache,
                            &mut ui_res.explorer_expanded,
                            &mut ui_res.count,
                            ui_res.workspace_studs.enabled,
                            ui_state.auth_store.credentials.is_some(),
                        );
                    });
                }
                layout::PanelKind::Properties => {
                    ui.add_enabled_ui(!onboarding_active, |ui| {
                        draw_properties(ui, ui_res, ui_state, queries)
                    });
                }
                layout::PanelKind::Output => panels::draw_output(ui, &mut ui_state.output_panel),
                layout::PanelKind::Viewport => return editor_viewport.draw(ui),
            }
            None
        },
    );
    if !panel_layout.is_shown(layout::PanelKind::Explorer) {
        ui_res.explorer_cache.dirty = true;
    }
    panel_layout
}

fn draw_properties(
    ui: &mut egui::Ui,
    ui_res: &mut UiResources,
    ui_state: &mut UiStateResources,
    queries: &mut UiQueries,
) {
    let has_entity_properties = ui_state.selection.entities.iter().any(|&entity| {
        queries
            .entities_query
            .get(entity)
            .is_ok_and(|(_, _, _, _, _, brick, _, _, _, _, _, _)| brick.is_some())
            || queries.explorer_query.get(entity).is_ok_and(
                |(_, _, _, _, _, server, local, module, image, texture, mesh, sound)| {
                    server.is_some()
                        || local.is_some()
                        || module.is_some()
                        || image.is_some()
                        || texture.is_some()
                        || mesh.is_some()
                        || sound.is_some()
                },
            )
    });
    let visuals = ui.visuals_mut();
    visuals.text_edit_bg_color = Some(egui::Color32::TRANSPARENT);
    visuals.widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;

    egui::ScrollArea::both()
        .id_salt("properties_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if has_entity_properties {
                let current_uid = ui_state
                    .auth_store
                    .credentials
                    .as_ref()
                    .map(|creds| creds.uid);
                panels::draw_properties(
                    ui,
                    &ui_state.selection.entities,
                    &mut ui_res.commands,
                    &mut queries.entities_query,
                    &mut ui_res.brick_colors,
                    &mut ui_res.materials,
                    &mut ui_res.studs_materials,
                    &mut ui_res.material_cache,
                    &ui_res.studs_assets,
                    ui_res.surface_library.as_deref(),
                    &queries.explorer_query,
                    &queries.texture_asset_query,
                    &mut ui_state.active_editor,
                    &queries.studs_query,
                    &queries.brick_materials,
                    &queries.spawn_locations,
                    &ui_res.workspace_studs,
                    &ui_res.asset_status,
                    current_uid,
                );
            } else if ui_state.selection.workspace_selected {
                panels::draw_workspace_properties(
                    ui,
                    &mut ui_res.gravity,
                    &mut ui_res.workspace_studs,
                );
            } else if ui_state.selection.players_selected {
                panels::draw_players_properties(ui, &mut ui_res.players_service);
            } else if ui_state.selection.lighting_selected {
                panels::draw_lighting_properties(ui, &mut ui_res.lighting_config);
            } else {
                ui.label(egui::RichText::new("Select an object to view its properties.").weak());
            }
        });
}
