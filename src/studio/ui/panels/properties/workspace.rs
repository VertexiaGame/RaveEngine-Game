use super::helpers::*;
use crate::common::game::bricks::components::Brick;
use avian3d::prelude::{CollisionLayers, Friction, GravityScale, Mass, Restitution, RigidBody};
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;


pub fn draw_workspace_properties(
    ui: &mut egui::Ui,
    gravity: &mut Option<ResMut<'_, avian3d::prelude::Gravity>>,
    workspace_studs: &mut ResMut<'_, crate::common::game::bricks::WorkspaceShowStuds>,
) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("Properties")
                .color(egui::Color32::from_rgb(0, 0, 0))
                .strong()
                .size(16.0),
        );
    });

    ui.add_space(8.0);
    let (sep_rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(sep_rect, 0.0, egui::Color32::from_rgb(212, 212, 212));
    ui.add_space(8.0);

    egui::CollapsingHeader::new(
        egui::RichText::new("Display")
            .color(egui::Color32::from_rgb(0, 0, 0))
            .strong()
            .size(14.0),
    )
    .default_open(true)
    .show(ui, |ui| {
        egui::Grid::new("properties_workspace_display_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Show Studs")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.checkbox(&mut workspace_studs.enabled, "");
                ui.end_row();
            });
    });

    ui.add_space(8.0);

    egui::CollapsingHeader::new(
        egui::RichText::new("Physics")
            .color(egui::Color32::from_rgb(0, 0, 0))
            .strong()
            .size(14.0),
    )
    .default_open(true)
    .show(ui, |ui| {
        egui::Grid::new("properties_workspace_physics_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("World Gravity")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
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
                            .color(egui::Color32::from_rgb(180, 60, 60))
                            .size(13.0),
                    );
                }
                ui.end_row();
            });
    });
}
