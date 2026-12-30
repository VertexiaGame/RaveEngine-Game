use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

pub(super) const SURFACE: egui::Color32 =
    egui::Color32::from_rgba_unmultiplied_const(61, 61, 61, 153);
pub(super) const SURFACE_HOVER: egui::Color32 =
    egui::Color32::from_rgba_unmultiplied_const(81, 81, 81, 204);
pub(super) const RAIL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(61, 61, 61, 64);
pub(super) const SECONDARY_TEXT: egui::Color32 = egui::Color32::from_gray(224);
pub(super) const CARD_RADIUS: f32 = 4.0;
pub(super) const HUD_INSET: f32 = 10.0;
pub(super) const HUD_GAP: f32 = 8.0;
pub(super) const HUD_BUTTON_SIDE: f32 = 52.0;
const PANEL_TRANSITION: f32 = 0.18;
const HOVER_TRANSITION: f32 = 0.12;
const PRESS_TRANSITION: f32 = 0.07;

pub(super) fn panel_visibility(ctx: &egui::Context, id: egui::Id, visible: bool) -> f32 {
    ctx.animate_bool_with_time_and_easing(
        id,
        visible,
        PANEL_TRANSITION,
        egui::emath::easing::quadratic_in_out,
    )
}

pub(super) fn hover_progress(response: &egui::Response) -> f32 {
    response.ctx.animate_bool_with_time(
        response.id.with("hover"),
        response.hovered() || response.has_focus(),
        HOVER_TRANSITION,
    )
}

pub(super) fn ui_scale(viewport: egui::Vec2) -> f32 {
    (viewport.x / 1280.0)
        .min(viewport.y / 720.0)
        .clamp(0.7, 1.2)
        .min(viewport.x / 640.0)
        .min(viewport.y / 540.0)
        .max(0.25)
}

pub(super) fn medium_font(ctx: &egui::Context, size: f32) -> egui::FontId {
    let medium = egui::FontFamily::Name("Medium".into());
    let family = if ctx.fonts(|fonts| fonts.families().contains(&medium)) {
        medium
    } else {
        egui::FontFamily::Proportional
    };
    egui::FontId::new(size, family)
}

pub(super) fn hud_icon_button(
    ui: &mut egui::Ui,
    texture: egui::TextureId,
    icon_size: egui::Vec2,
    scale: f32,
) -> egui::Response {
    let size = egui::Vec2::splat((HUD_BUTTON_SIDE * scale).round());
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hover = hover_progress(&response);
    let press = ui.ctx().animate_bool_with_time(
        response.id.with("press"),
        response.is_pointer_button_down_on(),
        PRESS_TRANSITION,
    );
    let fill = SURFACE.lerp_to_gamma(SURFACE_HOVER, hover.max(press));
    let icon_size = icon_size * (1.0 + 0.04 * hover - 0.10 * press);
    ui.painter()
        .rect_filled(rect, (CARD_RADIUS * scale).round(), fill);
    ui.painter().image(
        texture,
        egui::Rect::from_center_size(rect.center(), icon_size),
        super::main_menu::icon_uv(),
        egui::Color32::WHITE,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn style_scrollbar(ui: &mut egui::Ui, width: f32, inner: f32, outer: f32) {
    let style = ui.style_mut();
    style.spacing.scroll = egui::style::ScrollStyle {
        bar_width: width,
        bar_inner_margin: inner,
        bar_outer_margin: outer,
        foreground_color: true,
        ..egui::style::ScrollStyle::solid()
    };
    style.visuals.extreme_bg_color = egui::Color32::TRANSPARENT;
    style.visuals.widgets.inactive.fg_stroke.color = SECONDARY_TEXT;
    style.visuals.widgets.hovered.fg_stroke.color = egui::Color32::WHITE;
    style.visuals.widgets.active.fg_stroke.color = egui::Color32::WHITE;
}

pub fn configure_client_visuals(mut contexts: EguiContexts, mut initialized: Local<bool>) {
    if *initialized {
        return;
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    #[cfg(debug_assertions)]
    if crate::client::mode::app_mode() == "client" {
        ctx.all_styles_mut(|style| style.debug.show_unaligned = false);
    }

    let mut visuals = egui::Visuals::dark();
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.window_fill = egui::Color32::TRANSPARENT;
    visuals.window_stroke = egui::Stroke::NONE;
    visuals.selection.bg_fill = egui::Color32::from_rgb(116, 35, 203);
    visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::BLACK);
    ctx.set_visuals(visuals);

    let bold_font_bytes = std::fs::read(crate::common::core::assets::resolve_asset_path(
        "content/game/fonts/Ubuntu-Bold.ttf",
    ))
    .or_else(|_| {
        std::fs::read(crate::common::core::assets::resolve_asset_path(
            "content/game/fonts/Ubuntu-bold.ttf",
        ))
    })
    .unwrap_or_default();

    let medium_font_bytes = std::fs::read(crate::common::core::assets::resolve_asset_path(
        "content/game/fonts/Ubuntu-Medium.ttf",
    ))
    .or_else(|_| {
        std::fs::read(crate::common::core::assets::resolve_asset_path(
            "content/game/fonts/Ubuntu-medium.ttf",
        ))
    })
    .unwrap_or_default();

    let regular_font_bytes = std::fs::read(crate::common::core::assets::resolve_asset_path(
        "content/game/fonts/Ubuntu.ttf",
    ))
    .unwrap_or_default();

    let mut fonts = egui::FontDefinitions::default();
    let mut has_font = false;

    if !regular_font_bytes.is_empty() {
        fonts.font_data.insert(
            "Ubuntu-Regular".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(regular_font_bytes)),
        );
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "Ubuntu-Regular".to_owned());
        has_font = true;
    }

    if !medium_font_bytes.is_empty() {
        fonts.font_data.insert(
            "Ubuntu-Medium".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(medium_font_bytes)),
        );
        fonts.families.insert(
            egui::FontFamily::Name("Medium".into()),
            vec!["Ubuntu-Medium".to_owned()],
        );
    }

    if !bold_font_bytes.is_empty() {
        fonts.font_data.insert(
            "Ubuntu-Bold".to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bold_font_bytes)),
        );
        fonts.families.insert(
            egui::FontFamily::Name("Bold".into()),
            vec!["Ubuntu-Bold".to_owned()],
        );
        if !has_font {
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "Ubuntu-Bold".to_owned());
            has_font = true;
        }
    }

    if has_font {
        ctx.set_fonts(fonts);
    }

    *initialized = true;
}
