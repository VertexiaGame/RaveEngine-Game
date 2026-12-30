use super::visuals as theme;
use bevy_egui::egui::{self, Color32, Stroke};

pub(crate) const TOOLBAR_BUTTON_HEIGHT: f32 = 29.0;

pub(crate) fn divider(ui: &mut egui::Ui) {
    ui.add(egui::Separator::default().horizontal().spacing(1.0));
}

pub(crate) fn toolbar_separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(5.0, 18.0), egui::Sense::hover());
    ui.painter().vline(
        rect.center().x,
        rect.y_range(),
        Stroke::new(1.0, theme::BORDER),
    );
}

pub(crate) fn tab(label: impl Into<egui::WidgetText>, active: bool) -> egui::Button<'static> {
    egui::Button::selectable(active, label.into()).truncate()
}

pub(crate) fn panel_title(text: &str) -> egui::RichText {
    egui::RichText::new(text).size(12.0).strong()
}

pub(crate) fn panel_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::side_top_panel(style).inner_margin(style.spacing.menu_margin)
}

pub(crate) fn panel_header_size(ui: &egui::Ui) -> egui::Vec2 {
    egui::vec2(ui.available_width(), ui.spacing().interact_size.y)
}

pub(crate) fn panel_header(
    ui: &mut egui::Ui,
    action: egui::Button<'_>,
    enabled: bool,
    tooltip: &str,
    titles: impl FnOnce(&mut egui::Ui),
) -> egui::InnerResponse<egui::Response> {
    let size = panel_header_size(ui);
    let header = ui.allocate_ui_with_layout(
        size,
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            let action = ui
                .add_enabled_ui(enabled, |ui| {
                    ui.add_sized(
                        egui::Vec2::splat(size.y),
                        action.frame_when_inactive(false).stroke(Stroke::NONE),
                    )
                })
                .inner
                .on_hover_text(tooltip);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), titles);
            action
        },
    );
    ui.separator();
    ui.add_space(ui.spacing().item_spacing.y);
    header
}

pub(crate) fn toolbar_button(
    ui: &mut egui::Ui,
    icon: egui::TextureId,
    label: &str,
    active: bool,
) -> egui::Response {
    ui.add(
        egui::Button::image_and_text((icon, egui::vec2(17.0, 17.0)), label)
            .image_tint_follows_text_color(false)
            .frame_when_inactive(active)
            .selected(active)
            .min_size(egui::vec2(0.0, TOOLBAR_BUTTON_HEIGHT)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(crate) fn action(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    fill: Color32,
) -> egui::Response {
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for (widget, background) in [
            (&mut widgets.inactive, fill),
            (&mut widgets.hovered, fill.gamma_multiply(0.88)),
            (&mut widgets.active, fill.gamma_multiply(0.76)),
        ] {
            widget.bg_fill = background;
            widget.weak_bg_fill = background;
            widget.bg_stroke = Stroke::new(1.0, background);
            widget.fg_stroke = Stroke::new(1.0, Color32::WHITE);
        }
        ui.add_enabled(
            enabled,
            egui::Button::new(label).min_size(egui::vec2(0.0, 27.0)),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
    })
    .inner
}

pub(crate) fn chrome_frame() -> egui::Frame {
    egui::Frame::NONE.fill(theme::CHROME)
}

pub(crate) fn raised_frame(style: &egui::Style) -> egui::Frame {
    egui::Frame::window(style)
        .fill(theme::SURFACE)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(8)
}
