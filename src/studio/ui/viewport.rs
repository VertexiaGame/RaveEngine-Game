use super::{UiQueries, UiResources, UiStateResources, components, panels, visuals as theme};
use bevy::camera::Viewport;
use bevy::math::URect;
use bevy::prelude::{Resource, UVec2};
use bevy_egui::egui;

#[derive(Clone, Copy)]
pub(super) struct Canvas {
    rect: egui::Rect,
    layer: egui::LayerId,
    pixels: URect,
}

#[derive(Default, Resource)]
pub struct EditorViewport {
    pub(super) canvas: Option<Canvas>,
}

impl EditorViewport {
    pub(in crate::studio) fn draw(&mut self, ui: &mut egui::Ui) -> Option<egui::Rect> {
        if ui.is_sizing_pass() {
            return None;
        }
        let scale = ui.pixels_per_point();
        let bounds = ui.available_rect_before_wrap().intersect(ui.clip_rect());
        let pixels = aligned_pixels(bounds, scale)?;
        let rect = egui::Rect::from_min_max(
            egui::pos2(pixels.min.x as f32 / scale, pixels.min.y as f32 / scale),
            egui::pos2(pixels.max.x as f32 / scale, pixels.max.y as f32 / scale),
        );
        ui.allocate_rect(rect, egui::Sense::hover());
        self.canvas = Some(Canvas {
            rect,
            pixels,
            layer: ui.layer_id(),
        });
        Some(rect)
    }

    pub(crate) fn physical_bounds(&self, window_size: UVec2) -> Option<Viewport> {
        let canvas = self.canvas?;
        physical_viewport(canvas.pixels, window_size)
    }

    pub(crate) fn allows_pointer(&self, ctx: &egui::Context) -> bool {
        self.canvas.is_some_and(|canvas| {
            ctx.input(|input| input.pointer.latest_pos())
                .is_some_and(|pos| {
                    canvas.rect.contains(pos)
                        && ctx.layer_id_at(pos) == Some(canvas.layer)
                        && !ctx.egui_is_using_pointer()
                })
        })
    }
}

fn aligned_pixels(rect: egui::Rect, scale: f32) -> Option<URect> {
    if !rect.is_finite() || !rect.is_positive() || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let min = UVec2::new(
        (rect.left() * scale).ceil() as u32,
        (rect.top() * scale).ceil() as u32,
    );
    let max = UVec2::new(
        (rect.right() * scale).floor() as u32,
        (rect.bottom() * scale).floor() as u32,
    );
    (max.x > min.x && max.y > min.y).then_some(URect { min, max })
}

fn physical_viewport(pixels: URect, window_size: UVec2) -> Option<Viewport> {
    let min = pixels.min.min(window_size);
    let max = pixels.max.min(window_size);
    (max.x > min.x && max.y > min.y).then(|| Viewport {
        physical_position: min,
        physical_size: max - min,
        ..Default::default()
    })
}

pub(super) fn camera_controls_anchor(canvas: Canvas) -> egui::Pos2 {
    egui::pos2(canvas.rect.center().x, canvas.rect.bottom() - 10.0)
}

pub(super) fn draw_context_menu(
    ctx: &egui::Context,
    canvas: Canvas,
    ui_res: &mut UiResources,
    ui_state: &mut UiStateResources,
    queries: &UiQueries,
    icons: &super::assets::StudioTextures,
) {
    if let (Some(entity), Some(pos)) =
        (ui_state.context_menu.entity, ui_state.context_menu.position)
    {
        let mut open = true;
        egui::Popup::new(
            egui::Id::new(("studio_canvas_context_menu", entity)),
            ctx.clone(),
            egui::pos2(pos.x, pos.y),
            canvas.layer,
        )
        .kind(egui::PopupKind::Menu)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .open_bool(&mut open)
        .width(120.0)
        .show(|ui| {
            ui.set_min_width(120.0);
            panels::draw_entity_context_menu(
                ui,
                entity,
                &mut ui_res.commands,
                &mut ui_state.selection,
                &mut ui_state.copiedbuffer,
                &queries.entities_query,
                &mut ui_res.history,
                &queries.studs_query,
                &ui_res.brick_colors,
                &queries.brick_materials,
                &queries.mesh_asset_query,
                &queries.texture_asset_query,
                |entity| {
                    queries
                        .image_entities_query
                        .get(entity)
                        .ok()
                        .and_then(|row| row.3.copied())
                },
                &queries.sound_asset_query,
                &queries.spawn_locations,
                &mut ui_res.count,
                ui_res.workspace_studs.enabled,
                ui_state.auth_store.credentials.is_some(),
                icons,
                &queries.tool_scene,
                &mut ui_res.edit_actions,
            );
        });

        if !open {
            *ui_state.context_menu = Default::default();
        }
    }
}

pub(super) fn draw_selection_overlays(
    ctx: &egui::Context,
    ui_state: &UiStateResources,
    queries: &UiQueries,
    icons: &super::assets::StudioTextures,
    canvas: Option<Canvas>,
) {
    let super::assets::StudioTextures {
        brick_tex,
        script_tex,
        localscript_tex,
        modulescript_tex,
        image_tex,
        texture_tex,
        mesh_tex,
        sound_tex,
        ..
    } = *icons;
    if let Some(canvas) = canvas.filter(|_| ui_state.marquee_state.active) {
        egui::Area::new(egui::Id::new("marquee_overlay"))
            .interactable(false)
            .fixed_pos(egui::pos2(0.0, 0.0))
            .show(ctx, |ui| {
                if let (Some(start), Some(end)) = (
                    ui_state.marquee_state.start_pos,
                    ui_state.marquee_state.current_pos,
                ) {
                    let rect = egui::Rect::from_two_pos(
                        egui::pos2(start.x, start.y),
                        egui::pos2(end.x, end.y),
                    )
                    .intersect(canvas.rect);
                    if !rect.is_positive() {
                        return;
                    }
                    ui.painter()
                        .rect_filled(rect, 0.0, theme::ACCENT.gamma_multiply(0.10));
                    ui.painter().rect_stroke(
                        rect,
                        0.0,
                        egui::Stroke::new(1.5, theme::ACCENT),
                        egui::StrokeKind::Inside,
                    );
                }
            });
    }

    if let Some(dragged) = ui_state.dragged_entity.entity {
        if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
            let (drag_name, drag_icon) = match queries.explorer_query.get(dragged) {
                Ok((
                    _,
                    name,
                    _,
                    _,
                    _brick_opt,
                    s_opt,
                    l_opt,
                    m_opt,
                    image_opt,
                    texture_opt,
                    mesh_opt,
                    sound_opt,
                )) => {
                    let icon = if image_opt.is_some() {
                        image_tex
                    } else if texture_opt.is_some() {
                        texture_tex
                    } else if mesh_opt.is_some() {
                        mesh_tex
                    } else if sound_opt.is_some() {
                        sound_tex
                    } else if s_opt.is_some() {
                        script_tex
                    } else if l_opt.is_some() {
                        localscript_tex
                    } else if m_opt.is_some() {
                        modulescript_tex
                    } else {
                        brick_tex
                    };
                    (name.as_str().to_string(), icon)
                }
                Err(_) => ("Item".to_string(), brick_tex),
            };
            egui::Area::new(egui::Id::new("hierarchy_drag_ghost"))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .fixed_pos(pos + egui::vec2(14.0, 10.0))
                .show(ctx, |ui| {
                    components::raised_frame(ui.style())
                        .stroke(egui::Stroke::new(1.0, theme::ACCENT_BORDER))
                        .inner_margin(egui::Margin::symmetric(8, 4))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 0.0);
                                ui.add(egui::Image::new((drag_icon, egui::vec2(16.0, 16.0))));
                                ui.label(
                                    egui::RichText::new(&drag_name)
                                        .size(13.0)
                                        .color(theme::TEXT),
                                );
                            });
                        });
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_bounds_stay_inside_the_canvas_at_fractional_scale() {
        let canvas = egui::Rect::from_min_max(egui::pos2(12.1, 21.3), egui::pos2(523.4, 380.9));
        let pixels = aligned_pixels(canvas, 1.25).unwrap();
        let viewport = physical_viewport(pixels, UVec2::new(640, 450)).unwrap();
        assert_eq!(viewport.physical_position, UVec2::new(16, 27));
        assert_eq!(viewport.physical_size, UVec2::new(624, 423));
        assert!(physical_viewport(pixels, UVec2::new(640, 20)).is_none());
    }
}
