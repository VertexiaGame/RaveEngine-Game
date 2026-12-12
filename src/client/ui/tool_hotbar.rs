use crate::client::LocalPlayer;
use crate::client::avatar::image::decode_ui_image;
use crate::common::net::messages::{GameChannel, ToggleToolRequest};
use crate::common::net::player_life::PlayerLife;
use crate::common::net::tool_loadout::{TOOL_HOTBAR_SLOTS, ToolLoadout};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiTextureHandle, egui};
use lightyear::prelude::{Connected, MessageSender};

use super::health::paint_health_bar;
use super::main_menu::{MainMenuState, icon_uv};
use super::tool_thumbnails::ToolThumbnails;

const SLOT_SIZE: f32 = 62.0;
const SELECTED_SIZE: f32 = 72.0;
const SLOT_GAP: f32 = 10.0;
const ROW_HEIGHT: f32 = 88.0;
const SHIELD_SIZE: f32 = 68.0;
const HEALTH_SIZE: egui::Vec2 = egui::vec2(300.0, 30.0);
const HUD_WIDTH: f32 = 500.0;
const PANEL_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(61, 61, 61, 153);
const SHIELD_FILL: egui::Color32 = egui::Color32::from_rgba_unmultiplied_const(61, 61, 61, 76);
const SELECTED_BORDER: egui::Color32 = egui::Color32::from_gray(224);
const SHIELD_PNG: &[u8] = include_bytes!("../../../assets/content/game/ui/stuff/2nd.png");
const BACKPACK_PNG: &[u8] = include_bytes!("../../../assets/content/game/ui/stuff/back.png");
const SLOT_KEYS: [(KeyCode, KeyCode); TOOL_HOTBAR_SLOTS] = [
    (KeyCode::Digit1, KeyCode::Numpad1),
    (KeyCode::Digit2, KeyCode::Numpad2),
    (KeyCode::Digit3, KeyCode::Numpad3),
    (KeyCode::Digit4, KeyCode::Numpad4),
];

#[derive(Default)]
pub(crate) struct ToolHudTextures {
    icons: Option<[Option<egui::TextureId>; 2]>,
    thumbnails: ToolThumbnails,
}

pub(crate) fn draw_tool_hud(
    mut contexts: EguiContexts,
    mut images: ResMut<Assets<Image>>,
    mut textures: Local<ToolHudTextures>,
    keys: Res<ButtonInput<KeyCode>>,
    menu: Res<MainMenuState>,
    players: Query<(&PlayerLife, Option<&ToolLoadout>), With<LocalPlayer>>,
    mut senders: Query<&mut MessageSender<ToggleToolRequest>, With<Connected>>,
) {
    let Some((life, loadout)) = players.iter().next() else {
        return;
    };
    let slots = loadout.map_or([None; TOOL_HOTBAR_SLOTS], |loadout| *loadout.slots());
    let equipped = loadout.and_then(ToolLoadout::equipped_slot);
    let [shield, backpack] = *textures.icons.get_or_insert_with(|| {
        [SHIELD_PNG, BACKPACK_PNG].map(|bytes| {
            decode_ui_image(bytes)
                .map(|image| contexts.add_image(EguiTextureHandle::Strong(images.add(image))))
        })
    });
    let thumbnails = slots
        .map(|id| id.and_then(|id| textures.thumbnails.texture(id, &mut contexts, &mut images)));
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let can_toggle = life.is_alive() && !menu.visible;
    let shortcut = if can_toggle && !ctx.egui_wants_keyboard_input() {
        SLOT_KEYS
            .iter()
            .zip(slots)
            .position(|(&(digit, keypad), id)| {
                id.is_some() && keys.any_just_pressed([digit, keypad])
            })
    } else {
        None
    };

    let scale = (ctx.content_rect().width() / HUD_WIDTH).min(1.0);
    let clicked = egui::Area::new(egui::Id::new("client_tool_hud"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -10.0 * scale))
        .movable(false)
        .fade_in(false)
        .show(ctx, |ui| {
            let (hud, _) = ui.allocate_exact_size(
                egui::vec2(HUD_WIDTH, ROW_HEIGHT + HEALTH_SIZE.y) * scale,
                egui::Sense::hover(),
            );
            let row_center = egui::pos2(hud.center().x, hud.min.y + ROW_HEIGHT * scale / 2.0);
            let health = egui::Rect::from_center_size(
                egui::pos2(hud.center().x, hud.max.y - HEALTH_SIZE.y * scale / 2.0),
                HEALTH_SIZE * scale,
            );
            paint_health_bar(ui, health, scale, life);

            let step = (SLOT_SIZE + SLOT_GAP) * scale;
            let edge = (TOOL_HOTBAR_SLOTS as f32 + 1.0) * step / 2.0 + 3.0 * scale;
            let shield_center = row_center - egui::vec2(edge, 0.0);
            let shield_rect =
                egui::Rect::from_center_size(shield_center, egui::Vec2::splat(SHIELD_SIZE * scale));
            paint_shield(ui.painter(), shield_rect, shield, scale);

            let bag_center = row_center + egui::vec2(edge, 0.0);
            let bag_rect =
                egui::Rect::from_center_size(bag_center, egui::Vec2::splat(SLOT_SIZE * scale));
            ui.painter().rect_filled(bag_rect, 4.0 * scale, PANEL_FILL);
            paint_icon(
                ui.painter(),
                backpack,
                bag_center - egui::vec2(0.0, 0.5) * scale,
                egui::vec2(38.0, 43.0) * scale,
            );

            let mut clicked = None;
            for (slot, (id, thumbnail)) in slots.into_iter().zip(thumbnails).enumerate() {
                let center = row_center
                    + egui::vec2(
                        (slot as f32 - (TOOL_HOTBAR_SLOTS as f32 - 1.0) / 2.0) * step,
                        0.0,
                    );
                let selected = equipped == Some(slot);
                let size = if selected { SELECTED_SIZE } else { SLOT_SIZE };
                let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(size * scale));
                if can_toggle && id.is_some() {
                    let response = ui
                        .interact(rect, ui.id().with(slot), egui::Sense::CLICK)
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if response.clicked_by(egui::PointerButton::Primary) {
                        clicked = Some(slot);
                    }
                }
                paint_slot(ui.painter(), rect, slot, thumbnail, selected, scale);
            }
            clicked
        })
        .inner;

    if let Some(slot) = clicked.or(shortcut)
        && let Some(mut sender) = senders.iter_mut().next()
    {
        sender.send::<GameChannel>(ToggleToolRequest {
            generation: life.generation(),
            slot: slot as u8,
        });
    }
}

fn paint_slot(
    painter: &egui::Painter,
    rect: egui::Rect,
    slot: usize,
    thumbnail: Option<egui::TextureId>,
    selected: bool,
    scale: f32,
) {
    let radius = 4.0 * scale;
    painter.rect_filled(rect, radius, PANEL_FILL);
    if let Some(texture) = thumbnail {
        painter.add(
            egui::epaint::RectShape::filled(rect, radius, egui::Color32::WHITE)
                .with_texture(texture, icon_uv()),
        );
    }
    if selected {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(2.0 * scale, SELECTED_BORDER),
            egui::StrokeKind::Inside,
        );
    }
    let inset = if selected { 6.0 } else { 4.0 };
    painter.text(
        rect.min + egui::vec2(inset, inset) * scale,
        egui::Align2::LEFT_TOP,
        slot + 1,
        egui::FontId::proportional(14.0 * scale),
        egui::Color32::WHITE,
    );
}

fn paint_shield(
    painter: &egui::Painter,
    rect: egui::Rect,
    icon: Option<egui::TextureId>,
    scale: f32,
) {
    painter.rect_filled(rect, 7.0 * scale, SHIELD_FILL);
    let stroke = egui::Stroke::new(3.0 * scale, PANEL_FILL);
    let inner = rect.shrink(stroke.width / 2.0);
    let center = inner.center();
    let half = inner.width() / 2.0;
    let dash = 8.0 * scale;
    let radius = 5.0 * scale;
    let corner_end = half - 14.0 * scale;
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let point = |dx, dy| center + egui::vec2(x * dx, y * dy);
        let bevel = radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
        painter.add(egui::Shape::line(
            vec![
                point(corner_end, half),
                point(half - radius, half),
                point(half - bevel, half - bevel),
                point(half, half - radius),
                point(half, corner_end),
            ],
            stroke,
        ));
    }
    for side in [-half, half] {
        painter.line_segment(
            [
                center + egui::vec2(-dash, side),
                center + egui::vec2(dash, side),
            ],
            stroke,
        );
        painter.line_segment(
            [
                center + egui::vec2(side, -dash),
                center + egui::vec2(side, dash),
            ],
            stroke,
        );
    }
    paint_icon(
        painter,
        icon,
        center - egui::vec2(0.0, 0.5) * scale,
        egui::vec2(32.0, 35.0) * scale,
    );
}

fn paint_icon(
    painter: &egui::Painter,
    texture: Option<egui::TextureId>,
    center: egui::Pos2,
    size: egui::Vec2,
) {
    if let Some(texture) = texture {
        painter.image(
            texture,
            egui::Rect::from_center_size(center, size),
            icon_uv(),
            egui::Color32::WHITE,
        );
    }
}
