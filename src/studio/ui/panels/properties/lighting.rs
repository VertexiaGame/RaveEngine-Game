use super::helpers::property_grid;
use bevy::prelude::*;
use bevy_egui::egui;

pub fn draw_lighting_properties(
    ui: &mut egui::Ui,
    lighting_config: &mut ResMut<'_, crate::client::sky::LightingConfig>,
) {
    egui::CollapsingHeader::new(egui::RichText::new("Lighting").strong())
        .default_open(true)
        .show(ui, |ui| {
            property_grid("properties_lighting_grid").show(ui, |ui| {
                ui.label("Time of Day");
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

                ui.label("Latitude");
                ui.add(egui::Slider::new(&mut lighting_config.latitude, -90.0..=90.0).step_by(0.5));
                ui.end_row();

                ui.label("Sun Angular Radius");
                ui.add(
                    egui::Slider::new(&mut lighting_config.sun_angular_radius, 0.005..=0.1)
                        .step_by(0.001),
                );
                ui.end_row();

                ui.label("Moon Angular Radius");
                ui.add(
                    egui::Slider::new(&mut lighting_config.moon_angular_radius, 0.005..=0.1)
                        .step_by(0.001),
                );
                ui.end_row();

                ui.label("Star Density");
                ui.add(
                    egui::Slider::new(&mut lighting_config.star_density, 0.0..=1.0).step_by(0.01),
                );
                ui.end_row();

                ui.label("Night Ambient");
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

                ui.label("Sun Brightness");
                ui.add(
                    egui::Slider::new(&mut lighting_config.sun_illuminance, 0.0..=50000.0)
                        .step_by(500.0),
                );
                ui.end_row();

                ui.label("Moon Brightness");
                ui.add(
                    egui::Slider::new(&mut lighting_config.moon_illuminance, 0.0..=1000.0)
                        .step_by(10.0),
                );
                ui.end_row();

                ui.label("Ambient Brightness");
                ui.add(
                    egui::Slider::new(&mut lighting_config.ambient_brightness, 0.0..=5.0)
                        .step_by(0.05),
                );
                ui.end_row();

                ui.label("Fog Density");
                ui.add(
                    egui::Slider::new(&mut lighting_config.fog_density, 0.0..=5.0).step_by(0.05),
                );
                ui.end_row();
            });
        });

    egui::CollapsingHeader::new(egui::RichText::new("Procedural Clouds").strong())
        .default_open(true)
        .show(ui, |ui| {
            property_grid("properties_lighting_clouds_grid").show(ui, |ui| {
                ui.label("Volumetric Clouds");
                ui.checkbox(&mut lighting_config.volumetric_clouds, "");
                ui.end_row();

                ui.label("Render Scale");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_render_scale, 0.25..=1.0)
                        .step_by(0.05),
                );
                ui.end_row();

                ui.label("Raymarch Steps");
                ui.add(egui::Slider::new(
                    &mut lighting_config.cloud_raymarch_steps,
                    48..=100,
                ));
                ui.end_row();

                ui.label("Shadow Steps");
                ui.add(egui::Slider::new(
                    &mut lighting_config.cloud_shadow_steps,
                    1..=50,
                ));
                ui.end_row();

                ui.label("Planet Radius");
                ui.add(egui::Slider::new(
                    &mut lighting_config.planet_radius,
                    5e4..=1e7,
                ));
                ui.end_row();

                ui.label("Cloud Bottom Height");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_bottom_height, 1.0..=5e3)
                        .step_by(10.0),
                );
                ui.end_row();

                ui.label("Cloud Top Height");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_top_height, 1.0..=5e3)
                        .step_by(10.0),
                );
                ui.end_row();

                ui.label("Coverage");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_coverage, 0.0..=1.0).step_by(0.01),
                );
                ui.end_row();

                ui.label("Density");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_density, 0.001..=1.0)
                        .step_by(0.001),
                );
                ui.end_row();

                ui.label("Detail Strength");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_detail_strength, 0.0..=1.0)
                        .step_by(0.01),
                );
                ui.end_row();

                ui.label("Base Edge Softness");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_base_edge_softness, 0.0..=1.0)
                        .step_by(0.01),
                );
                ui.end_row();

                ui.label("Bottom Softness");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_bottom_softness, 0.01..=10.0)
                        .step_by(0.05),
                );
                ui.end_row();

                ui.label("Base Scale");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_base_scale, 0.1..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label("Detail Scale");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_detail_scale, 1.0..=100.0)
                        .step_by(1.0),
                );
                ui.end_row();

                ui.label("Shadow Step Size");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_shadow_step_size, 1.0..=100.0)
                        .step_by(1.0),
                );
                ui.end_row();

                ui.label("Shadow Step Multiply");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_shadow_step_multiply, 0.1..=10.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label("Forward Scattering G");
                ui.add(
                    egui::Slider::new(
                        &mut lighting_config.cloud_forward_scattering_g,
                        -10.0..=10.0,
                    )
                    .step_by(0.1),
                );
                ui.end_row();

                ui.label("Backward Scattering G");
                ui.add(
                    egui::Slider::new(
                        &mut lighting_config.cloud_backward_scattering_g,
                        -10.0..=10.0,
                    )
                    .step_by(0.1),
                );
                ui.end_row();

                ui.label("Scattering Lerp");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_scattering_lerp, 0.01..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label("Min Transmittance");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_min_transmittance, 0.01..=100.0)
                        .step_by(0.01),
                );
                ui.end_row();

                ui.label("Reprojection Strength");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_reprojection_strength, 0.0..=1.0)
                        .step_by(0.01),
                );
                ui.end_row();

                ui.label("Wind Velocity X");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_wind_velocity.x, -100.0..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label("Wind Velocity Y");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_wind_velocity.y, -100.0..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();

                ui.label("Wind Velocity Z");
                ui.add(
                    egui::Slider::new(&mut lighting_config.cloud_wind_velocity.z, -100.0..=100.0)
                        .step_by(0.1),
                );
                ui.end_row();
            });
        });
}
