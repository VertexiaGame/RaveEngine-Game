use super::{
    EditorViewport, UiQueries, UiResources, UiStateResources, assets, components, indicator,
    layout, panels, playtest, publishing, script_editor, viewport, visuals, workspace,
};
use crate::client::network::LeaveGame;
use bevy::prelude::{MessageReader, ResMut};
use bevy_egui::{EguiContexts, EguiTextureHandle, egui};

#[allow(deprecated)]
pub fn studio_ui(
    mut contexts: EguiContexts,
    mut ui_res: UiResources,
    mut ui_state: UiStateResources<'_>,
    mut queries: UiQueries<'_, '_>,
    mut editor_viewport: ResMut<EditorViewport>,
    mut leave_requests: MessageReader<LeaveGame>,
) {
    editor_viewport.canvas = None;
    if leave_requests.read().next().is_some() && ui_state.playtest_state.active {
        playtest::stop_playtest(&mut ui_res, &mut ui_state, &mut queries);
        return;
    }
    let Some(assets) = &ui_state.ui_assets else {
        return;
    };

    let icons = ui_state.texture_ids.register(&mut contexts, assets);
    let studio_avatar_tex = if let Some(handle) = ui_state.avatar_ui.image_handle.clone() {
        if ui_state.avatar_ui.avatar_tex_id.is_none() {
            let tex = contexts.add_image(EguiTextureHandle::Strong(handle));
            ui_state.avatar_ui.avatar_tex_id = Some(tex);
        }
        ui_state.avatar_ui.avatar_tex_id
    } else {
        ui_state.avatar_ui.avatar_tex_id = None;
        None
    };
    let studio_auth_creds = ui_state.auth_store.credentials.clone();

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let onboarding_active =
        *ui_state.onboarding_state.get() != crate::studio::tools::OnboardingState::Inactive;

    if ui_state.playtest_state.active {
        visuals::restore_fonts_after_playtest(ctx);
        playtest::draw_stop_overlay(ctx, &mut ui_res, &mut ui_state, &mut queries);
        return;
    }
    visuals::prepare_editor(ctx);

    let assets::StudioTextures {
        thumb_empty_tex,
        thumb_baseplate_tex,
        ..
    } = icons;

    let mut layout = layout::StudioLayout::load(ctx);
    egui::Panel::top("topbar")
        .frame(components::chrome_frame())
        .show(ctx, |ui| {
            panels::draw_top_bar(
                ui,
                &mut ui_res,
                &mut ui_state,
                &mut queries,
                &icons,
                onboarding_active,
                studio_auth_creds.as_ref(),
                studio_avatar_tex,
                &mut layout,
            );
        });
    let panel_layout = workspace::draw_docks(
        ctx,
        &mut layout,
        &mut ui_res,
        &mut ui_state,
        &mut queries,
        &icons,
        onboarding_active,
        &mut editor_viewport,
    );

    if ui_state.settings_window.open {
        panels::draw_settings_window(
            ctx,
            &mut ui_state.settings_window,
            &mut ui_state.graphics_settings,
            &mut ui_state.vrtx_save_settings,
            &mut ui_state.studio_settings,
            &mut ui_state.auth_flow,
            &mut ui_state.auth_store,
        );
    }

    publishing::draw_publishing(
        ctx,
        &ui_res,
        &mut ui_state,
        &queries,
        studio_auth_creds.as_ref(),
    );

    script_editor::draw_script_editor(
        ctx,
        &mut ui_res,
        &mut ui_state,
        &queries,
        &icons,
        &mut layout,
    );
    if ui_state.active_editor.entity.is_none() {
        layout.show_center(ctx, |_, ui| editor_viewport.draw(ui));
    } else {
        editor_viewport.canvas = None;
    }
    layout.save(ctx);

    if let Some(canvas) = editor_viewport.canvas.filter(|_| !onboarding_active) {
        viewport::draw_context_menu(ctx, canvas, &mut ui_res, &mut ui_state, &queries, &icons);
        let pointer_over_ui = !editor_viewport.allows_pointer(ctx) || panel_layout.dragging;
        let anchor = viewport::camera_controls_anchor(canvas);
        indicator::draw_indicator(
            ctx,
            &mut ui_state.cameraindicator,
            &mut queries.cameraquery,
            pointer_over_ui,
            anchor,
        );
        indicator::draw_fov_indicator(
            ctx,
            &mut ui_state.fovindicator,
            &mut queries.camera_projection_query,
            pointer_over_ui,
            anchor,
        );
    }

    if onboarding_active {
        panels::draw_onboarding(
            ctx,
            &mut ui_state.next_onboarding_state,
            &ui_state.onboarding_state,
            &mut ui_state.onboarding_data,
            &mut ui_res.commands,
            &mut ui_res.meshes,
            &mut ui_res.studs_materials,
            &ui_res.studs_assets,
            &mut ui_res.count,
            &mut ui_res.lighting_config,
            thumb_empty_tex,
            thumb_baseplate_tex,
            &ui_state.file_dialog_state,
            &mut *ui_state.auth_flow,
            &mut *ui_state.auth_store,
        );
    }

    viewport::draw_selection_overlays(ctx, &ui_state, &queries, editor_viewport.canvas);
    if *ui_res.physics_state == crate::common::game::physics::PhysicsSimulationState::Running {
        ui_state.open_website.open = false;
    }
    if let Some(target) = ui_state.open_website.draw(ctx, studio_auth_creds.as_ref()) {
        ui_res.commands.insert_resource(target);
        ui_res
            .commands
            .insert_resource(crate::studio::edit::EditStudioState::default());
    }
    if let Some(edit_place) = ui_state.edit_place.as_deref_mut()
        && crate::studio::edit::draw_open_place(ctx, edit_place, &mut ui_state.auth_flow)
    {
        *ui_state.auth_flow = crate::studio::auth::StudioAuthFlow::default();
        ui_res
            .commands
            .remove_resource::<crate::studio::edit::EditStudioTarget>();
        ui_res
            .commands
            .remove_resource::<crate::studio::edit::EditStudioState>();
        if edit_place.started_at_launch {
            ui_state
                .next_onboarding_state
                .set(crate::studio::tools::OnboardingState::TemplateSelection);
        }
    }
}
