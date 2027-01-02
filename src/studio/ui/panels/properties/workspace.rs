use super::helpers::property_grid;
use crate::common::game::bricks::components::WorkspaceDisableBevels;
use crate::studio::ui::visuals as theme;
use bevy::prelude::*;
use bevy_egui::egui;

pub fn draw_workspace_properties(
    ui: &mut egui::Ui,
    gravity: &mut Option<ResMut<'_, avian3d::prelude::Gravity>>,
    workspace_studs: &mut ResMut<'_, crate::common::game::bricks::WorkspaceShowStuds>,
    workspace_bevels: &mut ResMut<'_, WorkspaceDisableBevels>,
) {
    egui::CollapsingHeader::new(egui::RichText::new("Display").strong())
        .default_open(true)
        .show(ui, |ui| {
            property_grid("properties_workspace_display_grid").show(ui, |ui| {
                ui.label("Show Studs");
                ui.checkbox(&mut workspace_studs.enabled, "");
                ui.end_row();

                ui.label("Disable All Bevels");
                let mut disable_all_bevels = workspace_bevels.0;
                if ui.checkbox(&mut disable_all_bevels, "").changed() {
                    workspace_bevels.0 = disable_all_bevels;
                }
                ui.end_row();
            });
        });

    ui.add_space(4.0);

    egui::CollapsingHeader::new(egui::RichText::new("Physics").strong())
        .default_open(true)
        .show(ui, |ui| {
            property_grid("properties_workspace_physics_grid").show(ui, |ui| {
                ui.label("World Gravity");
                if let Some(g) = gravity {
                    let mut gravity_studs = -g.0.y / 0.28;
                    if ui
                        .add(
                            egui::DragValue::new(&mut gravity_studs)
                                .speed(1.0)
                                .range(0.0..=10000.0)
                                .suffix(" studs/s²"),
                        )
                        .changed()
                    {
                        g.0 = Vec3::new(0.0, -gravity_studs * 0.28, 0.0);
                    }
                } else {
                    ui.label(
                        egui::RichText::new("Gravity resource not found")
                            .color(theme::ERROR)
                            .size(13.0),
                    );
                }
                ui.end_row();
            });
        });
}
