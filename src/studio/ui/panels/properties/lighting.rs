use super::helpers::*;
use crate::common::game::bricks::components::Brick;
use avian3d::prelude::{CollisionLayers, Friction, GravityScale, Mass, Restitution, RigidBody};
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;


pub fn draw_lighting_properties(
    ui: &mut egui::Ui,
    lighting_config: &mut ResMut<'_, crate::client::sky::LightingConfig>,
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
        egui::RichText::new("Lighting")
            .color(egui::Color32::from_rgb(0, 0, 0))
            .strong()
            .size(14.0),
    )
    .default_open(true)
    .show(ui, |ui| {
        egui::Grid::new("properties_lighting_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Time of Day")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.time_of_day, 0.0..=24.0)
                        .step_by(0.05)
                        .custom_formatter(|val, _| {
                            let h = (val.floor() as u32) % 24;
                            let m = ((val - val.floor()) * 60.0).round() as u32;
                            format!("{:02}:{:02} ({:.2}h)", h, m, val)
                        }),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Latitude")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(egui::Slider::new(&mut lighting_config.latitude, -90.0..=90.0).step_by(0.5));
                ui.end_row();

                ui.label(
                    egui::RichText::new("Sun Angular Radius")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.sun_angular_radius, 0.005..=0.1)
                        .step_by(0.001),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Moon Angular Radius")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.moon_angular_radius, 0.005..=0.1)
                        .step_by(0.001),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Star Density")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.star_density, 0.0..=1.0).step_by(0.01),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Night Ambient")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                let night_ambient_srgba = lighting_config.night_ambient.to_srgba();
                let mut ambient_rgba = [
                    (night_ambient_srgba.red.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (night_ambient_srgba.green.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (night_ambient_srgba.blue.clamp(0.0, 1.0) * 255.0).round() as u8,
                    (night_ambient_srgba.alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
                ];
                if ui
                    .color_edit_button_srgba_unmultiplied(&mut ambient_rgba)
                    .changed()
                {
                    lighting_config.night_ambient = Color::Srgba(Srgba::new(
                        ambient_rgba[0] as f32 / 255.0,
                        ambient_rgba[1] as f32 / 255.0,
                        ambient_rgba[2] as f32 / 255.0,
                        ambient_rgba[3] as f32 / 255.0,
                    ));
                }
                ui.end_row();

                ui.label(
                    egui::RichText::new("Sun Brightness")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.sun_illuminance, 0.0..=50000.0)
                        .step_by(500.0),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Moon Brightness")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.moon_illuminance, 0.0..=1000.0)
                        .step_by(10.0),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Ambient Brightness")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.ambient_brightness, 0.0..=5.0)
                        .step_by(0.05),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Fog Density")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.fog_density, 0.0..=5.0).step_by(0.05),
                );
                ui.end_row();
            });
    });

    egui::CollapsingHeader::new(
        egui::RichText::new("Procedural Clouds")
            .color(egui::Color32::from_rgb(0, 0, 0))
            .strong()
            .size(14.0),
    )
    .default_open(true)
    .show(ui, |ui| {
        egui::Grid::new("properties_lighting_clouds_grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Volumetric Clouds")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.checkbox(&mut lighting_config.volumetric_clouds, "");
                ui.end_row();

                ui.label(
                    egui::RichText::new("Render Scale")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_render_scale, 0.25..=1.0)
                        .step_by(0.05),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Raymarch Steps")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(egui::Slider::new(
                    &mut lighting_config.cloud_raymarch_steps,
                    48..=100,
                ));
                ui.end_row();

                ui.label(
                    egui::RichText::new("Shadow Steps")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(egui::Slider::new(
                    &mut lighting_config.cloud_shadow_steps,
                    1..=50,
                ));
                ui.end_row();

                ui.label(
                    egui::RichText::new("Planet Radius")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(egui::Slider::new(
                    &mut lighting_config.planet_radius,
                    5e4..=1e7,
                ));
                ui.end_row();

                ui.label(
                    egui::RichText::new("Cloud Bottom Height")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_bottom_height, 1.0..=5e3)
                        .step_by(10.0),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Cloud Top Height")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_top_height, 1.0..=5e3)
                        .step_by(10.0),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Coverage")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_coverage, 0.0..=1.0).step_by(0.01),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Density")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_density, 0.001..=1.0)
                        .step_by(0.001),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Detail Strength")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_detail_strength, 0.0..=1.0)
                        .step_by(0.01),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Base Edge Softness")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_base_edge_softness, 0.0..=1.0)
                        .step_by(0.01),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Bottom Softness")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_bottom_softness, 0.01..=10.0)
                        .step_by(0.05),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Base Scale")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_base_scale, 0.1..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Detail Scale")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_detail_scale, 1.0..=100.0)
                        .step_by(1.0),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Shadow Step Size")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_shadow_step_size, 1.0..=100.0)
                        .step_by(1.0),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Shadow Step Multiply")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_shadow_step_multiply, 0.1..=10.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Forward Scattering G")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(
                        &mut lighting_config.cloud_forward_scattering_g,
                        -10.0..=10.0,
                    )
                    .step_by(0.1),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Backward Scattering G")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(
                        &mut lighting_config.cloud_backward_scattering_g,
                        -10.0..=10.0,
                    )
                    .step_by(0.1),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Scattering Lerp")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_scattering_lerp, 0.01..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Min Transmittance")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_min_transmittance, 0.01..=100.0)
                        .step_by(0.01),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Reprojection Strength")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_reprojection_strength, 0.0..=1.0)
                        .step_by(0.01),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Wind Velocity X")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_wind_velocity.x, -100.0..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Wind Velocity Y")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_wind_velocity.y, -100.0..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label(
                    egui::RichText::new("Wind Velocity Z")
                        .color(egui::Color32::from_rgb(60, 60, 60))
                        .size(13.0),
                );
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_wind_velocity.z, -100.0..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();
            });
    });
}
