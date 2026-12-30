mod menus;
mod ribbon;

use crate::studio::auth::StoredCredentials;
use crate::studio::tools::Selection;
use crate::studio::ui::{
    UiQueries, UiResources, UiStateResources, assets::StudioTextures, components,
    layout::StudioLayout, visuals as theme,
};
use bevy::prelude::*;
use bevy_egui::egui;

pub(in crate::studio::ui) fn draw_top_bar(
    ui: &mut egui::Ui,
    res: &mut UiResources,
    state: &mut UiStateResources,
    queries: &mut UiQueries,
    icons: &StudioTextures,
    onboarding_active: bool,
    auth_creds: Option<&StoredCredentials>,
    avatar_texture: Option<egui::TextureId>,
    layout: &mut StudioLayout,
) {
    egui::Frame::NONE
        .fill(theme::SURFACE)
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("studio_menu_scroll")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::MenuBar::new()
                        .style(|style: &mut egui::Style| {
                            style.spacing.button_padding = egui::vec2(7.0, 3.0);
                            let widgets = &mut style.visuals.widgets;
                            widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                            widgets.inactive.bg_stroke = egui::Stroke::NONE;
                        })
                        .ui(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            ui.label(
                                egui::RichText::new(crate::studio::APP_NAME)
                                    .size(14.0)
                                    .family(theme::medium(ui))
                                    .color(theme::INK),
                            );
                            ui.add_space(8.0);
                            ui.menu_button("File", |ui| {
                                menus::file(ui, res, state, queries, auth_creds)
                            });
                            ui.menu_button("Edit", |ui| menus::edit(ui, res, state));
                            ui.menu_button("Insert", |ui| {
                                menus::insert(ui, res, state, queries, icons, auth_creds)
                            });
                            ui.menu_button("View", |ui| {
                                menus::view(ui, res, state, queries, layout)
                            });
                            ui.menu_button("Test", |ui| {
                                menus::test(ui, res, state, queries, auth_creds)
                            });
                            if ui
                                .add(egui::Button::selectable(
                                    state.settings_window.open,
                                    "Settings",
                                ))
                                .clicked()
                            {
                                state.settings_window.open = !state.settings_window.open;
                            }
                            ui.add_space(8.0);
                            draw_status(ui, &state.diagnostics, auth_creds, avatar_texture);
                        });
                });
        });
    components::divider(ui);

    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.add_enabled_ui(!onboarding_active, |ui| {
                ribbon_row(ui, true, |ui| {
                    ribbon_row(ui, false, |ui| {
                        ribbon::transform_tools(ui, state, icons);
                    });
                    ribbon_row(ui, false, |ui| {
                        components::toolbar_separator(ui);
                        draw_snap(ui, &mut res.snap_config);
                    });
                    ribbon_row(ui, false, |ui| {
                        components::toolbar_separator(ui);
                        let add = components::toolbar_button(ui, icons.add_tex, "Add", false);
                        ribbon::insert_palette(&add, res, state, queries, icons, auth_creds);
                    });
                    ribbon_row(ui, false, |ui| {
                        components::toolbar_separator(ui);
                        ribbon::play_controls(ui, res, state, queries, icons, auth_creds);
                    });
                });
            });
        });
    components::divider(ui);
}

fn ribbon_row(ui: &mut egui::Ui, wrap: bool, add_contents: impl FnOnce(&mut egui::Ui)) {
    let size = egui::vec2(
        ui.available_size_before_wrap().x,
        components::TOOLBAR_BUTTON_HEIGHT,
    );
    let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(wrap);
    ui.allocate_ui_with_layout(size, layout, add_contents);
}

fn draw_status(
    ui: &mut egui::Ui,
    diagnostics: &bevy::diagnostic::DiagnosticsStore,
    credentials: Option<&StoredCredentials>,
    avatar: Option<egui::TextureId>,
) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let fps = diagnostics
            .get(&bevy::diagnostic::FrameTimeDiagnosticsPlugin::FPS)
            .and_then(|diagnostic| diagnostic.smoothed())
            .unwrap_or_default();
        ui.label(
            egui::RichText::new(format!("{fps:.0} FPS"))
                .small()
                .color(theme::MUTED),
        );
        if let Some(credentials) =
            credentials.filter(|credentials| !credentials.username.is_empty())
        {
            ui.add_space(8.0);
            ui.add(
                egui::Label::new(egui::RichText::new(&credentials.username).strong()).truncate(),
            )
            .on_hover_text(&credentials.username);
            if let Some(texture) = avatar {
                ui.add(
                    egui::Image::new((texture, egui::vec2(20.0, 20.0)))
                        .corner_radius(theme::RADIUS),
                );
            }
        }
    });
}

fn draw_snap(ui: &mut egui::Ui, snap: &mut crate::studio::tools::SnapConfig) {
    ui.checkbox(&mut snap.enabled, "Snap")
        .on_hover_text("Toggle snapping (G)");
    if snap.enabled {
        ui.add(
            egui::DragValue::new(&mut snap.distance)
                .speed(0.1)
                .range(0.01..=1000.0)
                .suffix(" stud"),
        )
        .on_hover_text("Move and scale increment");
        ui.add(
            egui::DragValue::new(&mut snap.rotation_angle)
                .speed(1.0)
                .range(0.01..=360.0)
                .suffix("°"),
        )
        .on_hover_text("Rotation increment");
    }
}

fn insert_decal(
    ui: &mut egui::Ui,
    icon: egui::TextureId,
    parent: Option<Entity>,
    is_logged_in: bool,
    commands: &mut Commands,
    history: &mut crate::studio::tools::UndoRedoHistory,
    selection: &mut Selection,
) -> bool {
    use crate::common::game::bricks::data::{BrickData, spawn_from_data};
    use crate::studio::tools::UndoCommand;

    let response = ui.add_enabled(
        is_logged_in && parent.is_some(),
        egui::Button::image_and_text((icon, egui::vec2(16.0, 16.0)), "Decal"),
    );
    let response = if is_logged_in {
        response.on_disabled_hover_text("Select a block to add a decal.")
    } else {
        response.on_disabled_hover_text(crate::studio::auth::LOGIN_REQUIRED_TOOLTIP)
    };
    let Some(parent) = parent.filter(|_| response.clicked()) else {
        return false;
    };
    let data = BrickData::decal(parent);
    let entity = spawn_from_data(commands, &data);
    history.push_command(UndoCommand::Spawn { entity, data });
    selection.replace_entities(vec![entity]);
    true
}
