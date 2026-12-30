use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

use super::visuals::{
    CARD_RADIUS, HUD_GAP, HUD_INSET, RAIL, SECONDARY_TEXT, SURFACE, hud_icon_button, medium_font,
    panel_visibility, style_scrollbar, ui_scale,
};

const SCOREBOARD_WIDTH: f32 = 258.0;

#[derive(Default)]
pub struct ScoreboardCache {
    names: Vec<String>,
    count: usize,
}

#[derive(Default)]
pub struct ScoreboardTextures {
    pub ld_handle: Option<Handle<Image>>,
    pub ld_tex: Option<egui::TextureId>,
}

#[derive(Resource)]
pub struct ScoreboardPanelState {
    pub visible: bool,
}
impl Default for ScoreboardPanelState {
    fn default() -> Self {
        Self { visible: true }
    }
}

pub fn draw_scoreboard(
    mut contexts: EguiContexts,
    query_players: Query<Ref<crate::common::net::components::Player>>,
    mut cache: Local<ScoreboardCache>,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut textures: Local<ScoreboardTextures>,
    mut panel_state: ResMut<ScoreboardPanelState>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let ld_handle = textures
        .ld_handle
        .get_or_insert_with(|| asset_server.load("content/game/ui/stuff/ld.png"))
        .clone();
    super::main_menu::prepare_icon(&ld_handle, &mut images);
    let ld_tex = if let Some(tex) = textures.ld_tex {
        tex
    } else {
        let tex = contexts.add_image(bevy_egui::EguiTextureHandle::Strong(ld_handle.clone()));
        textures.ld_tex = Some(tex);
        tex
    };

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    if keys.just_pressed(KeyCode::Tab) {
        panel_state.visible = !panel_state.visible;
    }
    if keys.pressed(KeyCode::Tab) {
        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        ctx.memory_mut(|m| m.stop_text_input());
    }
    ctx.input_mut(|i| {
        i.consume_key(egui::Modifiers::NONE, egui::Key::Tab);
        i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab);
    });

    let screen_rect = ctx.content_rect();
    let scale_factor = ui_scale(screen_rect.size());

    let mut changed = false;
    let mut count = 0;
    for player in &query_players {
        count += 1;
        changed |= player.is_changed();
    }
    if changed || count != cache.count {
        let mut players_map = std::collections::HashMap::new();
        for player in &query_players {
            let display_name = if player.username.is_empty() {
                format!("Player_{}", player.client_id)
            } else {
                player.username.clone()
            };
            players_map.insert(player.client_id, display_name);
        }
        cache.names = players_map.into_values().collect();
        cache.names.sort();
        cache.count = count;
        if cache.names.is_empty() {
            cache.names.push("LocalPlayer".to_string());
        }
    }

    let ld_icon_size = {
        let max = (28.0 * scale_factor).round();
        let size = images
            .get(&ld_handle)
            .map(|image| egui::vec2(image.width() as f32, image.height() as f32))
            .filter(|size| size.x > 0.0 && size.y > 0.0)
            .unwrap_or(egui::Vec2::splat(max));
        size * (max / size.max_elem())
    };

    let inset = (HUD_INSET * scale_factor).round();
    let button_resp = egui::Area::new(egui::Id::new("client_menu_button_area"))
        .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-inset, inset))
        .show(ctx, |ui| {
            hud_icon_button(ui, ld_tex, ld_icon_size, scale_factor)
        })
        .inner;
    if button_resp.clicked() {
        panel_state.visible = !panel_state.visible;
    }

    let anim = panel_visibility(
        ctx,
        egui::Id::new("scoreboard_visible"),
        panel_state.visible,
    );
    let origin = scoreboard_origin(button_resp.rect, scale_factor);
    let height = (250.0 * scale_factor)
        .round()
        .min(screen_rect.bottom() - origin.y);
    if anim <= 0.01 || height <= 61.0 * scale_factor {
        return;
    }

    egui::Area::new(egui::Id::new("client_scoreboard_area"))
        .fixed_pos(origin - egui::vec2(0.0, HUD_GAP * scale_factor * (1.0 - anim)))
        .fade_in(false)
        .interactable(panel_state.visible)
        .show(ctx, |ui| {
            ui.multiply_opacity(anim);
            draw_scoreboard_panel(ui, &cache.names, scale_factor, height);
        });
}

fn scoreboard_origin(button: egui::Rect, scale: f32) -> egui::Pos2 {
    let inset = (HUD_INSET * scale).round();
    egui::pos2(
        button.right() + inset - (SCOREBOARD_WIDTH * scale).round(),
        button.bottom() + (HUD_GAP * scale).round() - inset,
    )
}

fn draw_scoreboard_panel(ui: &mut egui::Ui, names: &[String], scale: f32, height: f32) {
    let width = (SCOREBOARD_WIDTH * scale).round();
    let padding = (HUD_INSET * scale).round();
    let radius = (CARD_RADIUS * scale).round();
    let gap = (5.0 * scale).round();
    let row_width = width - 2.0 * padding;
    let (panel, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());

    let rail_width = (6.0 * scale).round();
    let rail = egui::Rect::from_min_max(
        egui::pos2(panel.right() - rail_width, panel.top()),
        panel.right_bottom(),
    );
    let rail_radius = (3.0 * scale).round() as u8;
    ui.painter().rect_filled(
        rail,
        egui::CornerRadius {
            ne: rail_radius,
            se: rail_radius,
            nw: 0,
            sw: 0,
        },
        RAIL,
    );

    let content = egui::Rect::from_min_max(
        panel.min + egui::Vec2::splat(padding),
        panel.max - egui::vec2(0.0, padding),
    );
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(content));
    let thumb_width = (2.0 * scale).round().max(1.0);
    let outer_margin = ((rail_width - thumb_width) / 2.0).floor();
    ui.spacing_mut().item_spacing = egui::vec2(0.0, gap);
    style_scrollbar(
        &mut ui,
        thumb_width,
        padding - thumb_width - outer_margin,
        outer_margin,
    );

    let font_size = 14.0 * scale;
    let heading = medium_font(ui.ctx(), font_size);
    let username = medium_font(ui.ctx(), 13.0 * scale);
    let body = egui::FontId::proportional(font_size);
    let header_height = (36.0 * scale).round();
    let row_height = (24.0 * scale).round();
    let (header, _) =
        ui.allocate_exact_size(egui::vec2(row_width, header_height), egui::Sense::hover());
    draw_score_row(
        ui.painter(),
        header,
        radius,
        scale,
        ["Scoreboard", "K/O", "W/O"],
        [&heading, &heading],
    );

    egui::ScrollArea::vertical()
        .id_salt("scoreboard_players")
        .max_height(content.height() - header_height - gap)
        .auto_shrink([false, false])
        .show_rows(&mut ui, row_height, names.len(), |ui, rows| {
            for index in rows {
                let (knockouts, wipeouts) = if index >= 2 && index % 2 == 1 {
                    ("1", "12")
                } else {
                    ("12", "1")
                };
                let (row, _) =
                    ui.allocate_exact_size(egui::vec2(row_width, row_height), egui::Sense::hover());
                draw_score_row(
                    ui.painter(),
                    row,
                    radius,
                    scale,
                    [&names[index], knockouts, wipeouts],
                    [&username, &body],
                );
            }
        });
}

fn draw_score_row(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: f32,
    scale: f32,
    [name, knockouts, wipeouts]: [&str; 3],
    [name_font, stat_font]: [&egui::FontId; 2],
) {
    painter.rect_filled(rect, radius, SURFACE);
    let padding = (5.0 * scale).round();
    let column_width = (40.0 * scale).round();
    let name_x = rect.left() + padding;
    let wipeouts_x = rect.right() - padding;
    let knockouts_x = wipeouts_x - column_width;
    let name_width = knockouts_x - column_width - name_x;
    for (text, font, color, x, anchor, width) in [
        (
            name,
            name_font,
            egui::Color32::WHITE,
            name_x,
            egui::Align2::LEFT_CENTER,
            name_width,
        ),
        (
            knockouts,
            stat_font,
            SECONDARY_TEXT,
            knockouts_x,
            egui::Align2::RIGHT_CENTER,
            column_width,
        ),
        (
            wipeouts,
            stat_font,
            SECONDARY_TEXT,
            wipeouts_x,
            egui::Align2::RIGHT_CENTER,
            column_width,
        ),
    ] {
        let mut job =
            egui::text::LayoutJob::simple_singleline(text.to_owned(), font.clone(), color);
        job.wrap.max_width = width;
        job.wrap.max_rows = 1;
        let galley = painter.layout_job(job);
        let pos = anchor
            .anchor_size(egui::pos2(x, rect.center().y), galley.size())
            .min;
        painter.galley_with_override_text_color(
            pos + egui::vec2(0.0, scale),
            galley.clone(),
            egui::Color32::from_black_alpha(64),
        );
        painter.galley(pos, galley, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoreboard_header_follows_toggle_at_different_scales() {
        for (viewport, expected_scale) in [
            (egui::vec2(360.0, 640.0), 0.5625),
            (egui::vec2(640.0, 360.0), 360.0 / 540.0),
            (egui::vec2(1280.0, 720.0), 1.0),
            (egui::vec2(1920.0, 600.0), 600.0 / 720.0),
            (egui::vec2(1920.0, 1080.0), 1.2),
        ] {
            let ctx = egui::Context::default();
            let scale = ui_scale(viewport);
            assert!((scale - expected_scale).abs() < 0.001);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::pos2(21.0, 17.0), viewport)),
                ..Default::default()
            };
            let draw = |ui: &mut egui::Ui| {
                let ctx = ui.ctx();
                let inset = (HUD_INSET * scale).round();
                let button = egui::Area::new(egui::Id::new("test_scoreboard_button"))
                    .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-inset, inset))
                    .fade_in(false)
                    .show(ctx, |ui| {
                        hud_icon_button(
                            ui,
                            egui::TextureId::Managed(0),
                            egui::vec2(28.0, 28.0),
                            scale,
                        )
                    })
                    .inner;
                egui::Area::new(egui::Id::new("test_aligned_scoreboard"))
                    .fixed_pos(scoreboard_origin(button.rect, scale))
                    .fade_in(false)
                    .show(ctx, |ui| {
                        draw_scoreboard_panel(ui, &["Player".to_owned()], scale, 250.0)
                    });
            };
            let _ = ctx.run_ui(input.clone(), draw);
            let output = ctx.run_ui(input, draw);
            let rects: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.fill == SURFACE => Some(rect.rect),
                    _ => None,
                })
                .collect();
            assert_eq!(rects.len(), 3);
            let [button, header, player] = rects[..] else {
                unreachable!()
            };
            assert!((header.right() - button.right()).abs() < 0.1);
            assert!((player.right() - button.right()).abs() < 0.1);
            assert!((header.top() - button.bottom() - (HUD_GAP * scale).round()).abs() < 0.1);
        }
    }

    #[test]
    fn scoreboard_rows_share_stat_columns_and_truncate_long_names() {
        let ctx = egui::Context::default();
        let names = ["long_username".repeat(12), "PlayerTwo".to_owned()];
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            draw_scoreboard_panel(ui, &names, 1.0, 250.0);
        });

        let mut cards = Vec::new();
        let mut texts = Vec::new();
        for shape in &output.shapes {
            match &shape.shape {
                egui::Shape::Rect(rect) if rect.fill == SURFACE => cards.push(rect.rect),
                egui::Shape::Text(text) if text.override_text_color.is_none() => texts.push(text),
                _ => {}
            }
        }
        assert_eq!(cards.len(), 3);
        assert_eq!(cards[0].size(), egui::vec2(238.0, 36.0));
        for row in &cards[1..] {
            assert_eq!(row.size(), egui::vec2(238.0, 24.0));
            assert_eq!(row.left(), cards[0].left());
        }
        for pair in cards.windows(2) {
            assert_eq!(pair[1].top() - pair[0].bottom(), 5.0);
        }
        assert!(texts.iter().any(|text| text.galley.elided));
        let text_size = |label| {
            let text = texts
                .iter()
                .find(|text| text.galley.text() == label)
                .unwrap();
            text.galley.job.sections[0].format.font_id.size
        };
        assert_eq!(text_size("PlayerTwo"), 13.0);
        assert_eq!(text_size("Scoreboard"), 14.0);
        assert_eq!(text_size("12"), 14.0);
        for (heading, value) in [("K/O", "12"), ("W/O", "1")] {
            let right_edge = |label| {
                let text = texts
                    .iter()
                    .find(|text| text.galley.text() == label)
                    .unwrap();
                text.pos.x + text.galley.size().x
            };
            assert!((right_edge(heading) - right_edge(value)).abs() <= 0.5);
        }
    }
}
