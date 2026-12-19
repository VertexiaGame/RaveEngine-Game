use bevy_egui::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke};
use std::sync::Arc;

pub(crate) const SURFACE: Color32 = Color32::WHITE;
pub(crate) const CHROME: Color32 = Color32::from_rgb(245, 246, 248);
pub(crate) const SUNKEN: Color32 = Color32::from_rgb(238, 241, 245);
pub(crate) const BORDER: Color32 = Color32::from_rgb(216, 222, 230);
pub(crate) const BORDER_STRONG: Color32 = Color32::from_rgb(191, 201, 213);
pub(crate) const INK: Color32 = Color32::from_rgb(27, 38, 51);
pub(crate) const TEXT: Color32 = Color32::from_rgb(45, 59, 75);
pub(crate) const MUTED: Color32 = Color32::from_rgb(87, 101, 118);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(43, 95, 174);
pub(crate) const ACCENT_LIGHT: Color32 = Color32::from_rgb(229, 238, 254);
pub(crate) const ACCENT_BORDER: Color32 = Color32::from_rgb(173, 194, 235);
pub(crate) const HOVER: Color32 = Color32::from_rgb(235, 240, 247);
pub(crate) const ERROR: Color32 = Color32::from_rgb(174, 48, 51);
pub(crate) const ERROR_LIGHT: Color32 = Color32::from_rgb(255, 239, 239);
pub(crate) const WARNING: Color32 = Color32::from_rgb(126, 83, 14);
pub(crate) const SUCCESS: Color32 = Color32::from_rgb(32, 113, 81);

pub(crate) const CONTROL_HEIGHT: f32 = 21.0;
pub(crate) const RADIUS: u8 = 4;

pub(crate) fn medium(ui: &egui::Ui) -> FontFamily {
    let family = FontFamily::Name("Medium".into());
    if ui.fonts(|fonts| fonts.definitions().families.contains_key(&family)) {
        family
    } else {
        FontFamily::Proportional
    }
}

const SHADOW: egui::epaint::Shadow = egui::epaint::Shadow {
    offset: [0, 4],
    blur: 16,
    spread: 0,
    color: Color32::from_black_alpha(30),
};

const FONT_STATE: &str = "studio_fonts_configured";

pub(crate) fn prepare_editor(ctx: &egui::Context) {
    let style = ctx.data_mut(|data| {
        data.get_temp_mut_or_insert_with(egui::Id::new("studio_light_style"), || {
            Arc::new(light_style())
        })
        .clone()
    });
    ctx.set_theme(egui::Theme::Light);
    if !Arc::ptr_eq(&ctx.style_of(egui::Theme::Light), &style) {
        ctx.set_style_of(egui::Theme::Light, style);
    }

    let font_id = egui::Id::new(FONT_STATE);
    if !ctx.data(|data| data.get_temp::<bool>(font_id).unwrap_or_default()) {
        ctx.set_fonts(studio_fonts());
        ctx.data_mut(|data| data.insert_temp(font_id, true));
    }
}

pub(crate) fn restore_fonts_after_playtest(ctx: &egui::Context) {
    ctx.data_mut(|data| data.remove::<bool>(egui::Id::new(FONT_STATE)));
}

fn light_style() -> egui::Style {
    let mut visuals = egui::Visuals::light();
    visuals.window_fill = SURFACE;
    visuals.panel_fill = SURFACE;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(9);
    visuals.window_shadow = SHADOW;
    visuals.popup_shadow = SHADOW;
    visuals.menu_corner_radius = CornerRadius::same(7);
    visuals.extreme_bg_color = SUNKEN;
    visuals.faint_bg_color = CHROME;
    visuals.text_edit_bg_color = Some(CHROME);
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = ACCENT;
    visuals.error_fg_color = ERROR;
    visuals.warn_fg_color = WARNING;
    visuals.selection.bg_fill = ACCENT_LIGHT;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.noninteractive.bg_fill = CHROME;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);

    for (widget, fill, border, foreground) in [
        (&mut visuals.widgets.inactive, SURFACE, BORDER, TEXT),
        (&mut visuals.widgets.hovered, HOVER, BORDER_STRONG, INK),
        (&mut visuals.widgets.active, ACCENT_LIGHT, ACCENT, ACCENT),
        (
            &mut visuals.widgets.open,
            ACCENT_LIGHT,
            ACCENT_BORDER,
            ACCENT,
        ),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.bg_stroke = Stroke::new(1.0, border);
        widget.fg_stroke = Stroke::new(1.0, foreground);
        widget.corner_radius = CornerRadius::same(RADIUS);
        widget.expansion = 0.0;
    }

    visuals.widgets.inactive.bg_fill = SUNKEN;

    let mut style = egui::Style {
        visuals,
        ..Default::default()
    };
    style.text_styles.extend([
        (egui::TextStyle::Small, FontId::proportional(11.0)),
        (egui::TextStyle::Body, FontId::proportional(13.0)),
        (egui::TextStyle::Button, FontId::proportional(13.0)),
        (egui::TextStyle::Heading, FontId::proportional(17.0)),
        (egui::TextStyle::Monospace, FontId::monospace(13.0)),
    ]);
    style.spacing.item_spacing = egui::vec2(5.0, 3.0);
    style.spacing.button_padding = egui::vec2(8.0, 3.0);
    style.spacing.interact_size = egui::vec2(36.0, CONTROL_HEIGHT);
    style.spacing.window_margin = egui::Margin::same(12);
    style.spacing.menu_margin = egui::Margin::same(5);
    style.spacing.text_edit_width = 140.0;
    style.spacing.scroll.bar_width = 7.0;
    style.spacing.scroll.floating_width = 3.0;
    style.spacing.scroll.fade.strength = 0.0;
    style.interaction.selectable_labels = false;
    style
}

fn studio_fonts() -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    for (name, path, family) in [
        (
            "Ubuntu",
            "content/game/fonts/Ubuntu-Regular.ttf",
            FontFamily::Proportional,
        ),
        (
            "JetBrains Mono",
            "content/studio/fonts/JetBrainsMono-Regular.ttf",
            FontFamily::Monospace,
        ),
    ] {
        if let Ok(bytes) = std::fs::read(crate::common::core::assets::resolve_asset_path(path)) {
            fonts
                .font_data
                .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, name.to_owned());
        }
    }
    let proportional = fonts.families[&FontFamily::Proportional].clone();
    let mut medium_fonts = proportional;
    if let Ok(bytes) = std::fs::read(crate::common::core::assets::resolve_asset_path(
        "content/game/fonts/Ubuntu-Medium.ttf",
    )) {
        let name = "Ubuntu-Medium".to_owned();
        fonts
            .font_data
            .insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        medium_fonts.insert(0, name);
    }
    fonts
        .families
        .insert(FontFamily::Name("Medium".into()), medium_fonts);
    fonts
}
