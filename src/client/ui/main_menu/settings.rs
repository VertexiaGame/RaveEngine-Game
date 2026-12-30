use bevy::audio::{
    AudioSink, AudioSinkPlayback, GlobalVolume, PlaybackSettings, SpatialAudioSink, Volume,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, PrimaryWindow, WindowMode};
use bevy_egui::egui;

use super::super::visuals::style_scrollbar;
use super::{
    MenuMetrics, PILL_IDLE, PILL_IDLE_HOVER, PILL_SELECTED, ROW_BG, TEXT_DARK, TEXT_LIGHT,
    pill_fill,
};
use crate::common::core::performance::{
    CloudQuality, GraphicsSettings, ShadowQuality, ViewDistance, VsyncMode,
};
use crate::common::game::assets::components::Sound;

#[derive(SystemParam)]
pub struct SettingsParams<'w, 's> {
    graphics: Option<ResMut<'w, GraphicsSettings>>,
    window: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
    master: Option<ResMut<'w, GlobalVolume>>,
    muted_volume: Local<'s, Option<Volume>>,
    sinks: Query<
        'w,
        's,
        (
            &'static PlaybackSettings,
            Option<&'static mut AudioSink>,
            Option<&'static mut SpatialAudioSink>,
        ),
        (
            Without<Sound>,
            Or<(With<AudioSink>, With<SpatialAudioSink>)>,
        ),
    >,
}

#[derive(Default)]
pub(super) struct MenuSettings {
    graphics: Option<GraphicsSettings>,
    pub(super) fullscreen: Option<bool>,
    audio: Option<AudioOptions>,
}

struct AudioOptions {
    volume: Volume,
    muted: bool,
}

impl SettingsParams<'_, '_> {
    pub(super) fn snapshot(&self) -> MenuSettings {
        MenuSettings {
            graphics: self.graphics.as_deref().cloned(),
            fullscreen: self
                .window
                .single()
                .ok()
                .map(|window| window.mode != WindowMode::Windowed),
            audio: self.master.as_ref().map(|master| AudioOptions {
                volume: self.muted_volume.unwrap_or(master.volume),
                muted: self.muted_volume.is_some(),
            }),
        }
    }

    pub(super) fn apply(&mut self, settings: MenuSettings) {
        if let (Some(graphics), Some(next)) = (&mut self.graphics, settings.graphics) {
            graphics.set_if_neq(next);
        }
        if let Some(fullscreen) = settings.fullscreen
            && let Ok(mut window) = self.window.single_mut()
            && fullscreen != (window.mode != WindowMode::Windowed)
        {
            window.mode = if fullscreen {
                WindowMode::BorderlessFullscreen(MonitorSelection::Current)
            } else {
                WindowMode::Windowed
            };
        }
        if let (Some(master), Some(audio)) = (&mut self.master, settings.audio) {
            *self.muted_volume = audio.muted.then_some(audio.volume);
            let volume = if audio.muted {
                Volume::SILENT
            } else {
                audio.volume
            };
            if master.volume != volume {
                master.volume = volume;
                for (playback, sink, spatial_sink) in &mut self.sinks {
                    if let Some(mut sink) = sink {
                        sink.set_volume(playback.volume * volume);
                    }
                    if let Some(mut sink) = spatial_sink {
                        sink.set_volume(playback.volume * volume);
                    }
                }
            }
        }
    }
}

impl MenuSettings {
    pub(super) fn draw(&mut self, ui: &mut egui::Ui, m: &MenuMetrics, height: f32, opacity: f32) {
        let (body, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::hover(),
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            ui.multiply_opacity(opacity);
            ui.set_clip_rect(ui.clip_rect().intersect(body));
            style_scrollbar(ui, (2.0 * m.scale).round().max(1.0), m.inset, 0.0);
            let style = ui.style_mut();
            style.spacing.item_spacing = egui::vec2(m.inset, 2.0 * m.scale);
            style.spacing.interact_size = (egui::vec2(40.0, 26.0) * m.scale).round();
            style.spacing.button_padding = (egui::vec2(8.0, 3.0) * m.scale).round();
            style.spacing.slider_width = 94.0 * m.scale;
            style.override_font_id = Some(m.name_font.clone());
            style.visuals.override_text_color = Some(TEXT_LIGHT);
            style.visuals.widgets.inactive.weak_bg_fill = PILL_IDLE;
            style.visuals.widgets.inactive.bg_fill = PILL_IDLE;
            style.visuals.widgets.hovered.weak_bg_fill = PILL_IDLE_HOVER;
            style.visuals.widgets.active.weak_bg_fill = PILL_IDLE_HOVER;
            style.visuals.selection.bg_fill = PILL_SELECTED;

            egui::ScrollArea::vertical()
                .id_salt("client_settings")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.fullscreen.is_some() || self.graphics.is_some() {
                        section(ui, m, "Display", |ui| {
                            if let Some(fullscreen) = &mut self.fullscreen {
                                choice(
                                    ui,
                                    m,
                                    "Window mode",
                                    fullscreen,
                                    &[(false, "Windowed"), (true, "Fullscreen")],
                                );
                            }
                            if let Some(graphics) = &mut self.graphics {
                                choice(
                                    ui,
                                    m,
                                    "VSync",
                                    &mut graphics.vsync,
                                    &[
                                        (VsyncMode::Off, "Off"),
                                        (VsyncMode::On, "On"),
                                        (VsyncMode::Adaptive, "Adaptive"),
                                    ],
                                );
                            }
                        });
                    }

                    if let Some(audio) = &mut self.audio {
                        section(ui, m, "Audio", |ui| {
                            row(ui, "Master volume", |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(if audio.muted {
                                            "Unmute"
                                        } else {
                                            "Mute"
                                        })
                                        .selected(audio.muted),
                                    )
                                    .clicked()
                                {
                                    audio.muted = !audio.muted;
                                }
                                let mut percent = audio.volume.to_linear() * 100.0;
                                if ui
                                    .add(
                                        egui::Slider::new(&mut percent, 0.0..=100.0)
                                            .integer()
                                            .suffix("%"),
                                    )
                                    .changed()
                                {
                                    audio.volume = Volume::Linear(percent / 100.0);
                                }
                            });
                        });
                    }

                    if let Some(graphics) = &mut self.graphics {
                        section(ui, m, "Graphics", |ui| {
                            choice(
                                ui,
                                m,
                                "Shadows",
                                &mut graphics.shadow_quality,
                                &[
                                    (ShadowQuality::Off, "Off"),
                                    (ShadowQuality::Low, "Low"),
                                    (ShadowQuality::Medium, "Medium"),
                                    (ShadowQuality::High, "High"),
                                ],
                            );
                            choice(
                                ui,
                                m,
                                "Clouds",
                                &mut graphics.cloud_quality,
                                &[
                                    (CloudQuality::Off, "Off"),
                                    (CloudQuality::Low, "Low"),
                                    (CloudQuality::Medium, "Medium"),
                                    (CloudQuality::High, "High"),
                                ],
                            );
                            choice(
                                ui,
                                m,
                                "View distance",
                                &mut graphics.view_distance,
                                &[
                                    (ViewDistance::Low, "Low"),
                                    (ViewDistance::Medium, "Medium"),
                                    (ViewDistance::High, "High"),
                                ],
                            );
                            choice(
                                ui,
                                m,
                                "Bloom",
                                &mut graphics.bloom,
                                &[(false, "Off"), (true, "On")],
                            );
                        });
                    }
                });
        });
    }
}

fn section(ui: &mut egui::Ui, m: &MenuMetrics, title: &str, controls: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(ROW_BG)
        .corner_radius(m.radius)
        .inner_margin(egui::Margin::symmetric(
            (10.0 * m.scale).round() as i8,
            m.inset as i8,
        ))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(title).strong());
            controls(ui);
        });
    ui.add_space(m.inset);
}

fn row(ui: &mut egui::Ui, label: &str, control: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let label = ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.push_id(label.id, control);
        });
    });
}

fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    m: &MenuMetrics,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
) {
    row(ui, label, |ui| {
        let selected = options
            .iter()
            .find(|(option, _)| option == value)
            .map_or("", |(_, text)| *text);
        let size = egui::vec2((144.0 * m.scale).round(), ui.spacing().interact_size.y);
        let (rect, button) = ui.allocate_exact_size(size, egui::Sense::click());
        button.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::WidgetType::ComboBox,
                ui.is_enabled(),
                format!("{label}: {selected}"),
            )
        });
        let popup = egui::Popup::from_toggle_button_response(&button);
        let open = popup.is_open() ^ button.clicked();
        let color = paint_choice_button(ui, m, rect, &button, selected, open);
        let chevron = rect.right_center() - egui::vec2(12.0 * m.scale, 0.0);
        let turn = ui
            .ctx()
            .animate_bool_with_time(button.id.with("chevron"), open, 0.16);
        let rotation = egui::emath::Rot2::from_angle(std::f32::consts::PI * turn);
        let points = [
            egui::vec2(-4.0, -2.0),
            egui::vec2(0.0, 2.0),
            egui::vec2(4.0, -2.0),
        ]
        .map(|point| chevron + rotation * (point * m.scale));
        ui.painter().add(egui::Shape::line(
            points.to_vec(),
            egui::Stroke::new(1.5 * m.scale, color),
        ));

        let opacity = ui.painter().opacity();
        let gap = m.inset;
        popup
            .gap(gap)
            .width(rect.width())
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .frame(
                egui::Frame::new()
                    .fill(egui::Color32::from_gray(61).gamma_multiply(opacity))
                    .corner_radius(m.radius)
                    .inner_margin(egui::Margin::same(gap as i8)),
            )
            .show(|ui| {
                ui.multiply_opacity(opacity);
                ui.spacing_mut().item_spacing.y = gap;
                let option_size = egui::vec2(rect.width() - 2.0 * gap, rect.height());
                for &(option, text) in options {
                    let (rect, response) =
                        ui.allocate_exact_size(option_size, egui::Sense::click());
                    let selected = option == *value;
                    response.widget_info(|| {
                        egui::WidgetInfo::selected(
                            egui::WidgetType::SelectableLabel,
                            ui.is_enabled(),
                            selected,
                            text,
                        )
                    });
                    paint_choice_button(ui, m, rect, &response, text, selected);
                    if response.clicked() {
                        *value = option;
                        ui.close();
                        button.request_focus();
                    }
                }
            });
    });
}

fn paint_choice_button(
    ui: &egui::Ui,
    m: &MenuMetrics,
    rect: egui::Rect,
    response: &egui::Response,
    text: &str,
    selected: bool,
) -> egui::Color32 {
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let painter = ui.painter();
    painter.rect_filled(rect, m.radius, pill_fill(selected, response));
    let color = if selected { TEXT_DARK } else { TEXT_LIGHT };
    painter.text(
        rect.left_center() + egui::vec2(10.0 * m.scale, 0.0),
        egui::Align2::LEFT_CENTER,
        text,
        m.name_font.clone(),
        color,
    );
    color
}
