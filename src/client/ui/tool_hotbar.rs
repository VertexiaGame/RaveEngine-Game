use crate::client::LocalPlayer;
use crate::client::avatar::image::decode_ui_image;
use crate::common::net::messages::{ActivateToolRequest, GameChannel, ToggleToolRequest};
use crate::common::net::player_life::PlayerLife;
use crate::common::net::tool_loadout::{TOOL_HOTBAR_SLOTS, ToolLoadout};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiTextureHandle, egui};
use lightyear::prelude::{Connected, MessageSender};

use super::health::paint_health_bar;
use super::main_menu::{MainMenuState, icon_uv};
use super::tool_thumbnails::ToolThumbnails;
use super::visuals::{
    CARD_RADIUS, HUD_INSET, RAIL, SECONDARY_TEXT, SURFACE, SURFACE_HOVER, hover_progress,
    medium_font, style_scrollbar, ui_scale,
};

const SLOT_SIZE: f32 = 62.0;
const SELECTED_SIZE: f32 = 72.0;
const SLOT_GAP: f32 = 10.0;
const ROW_HEIGHT: f32 = 88.0;
const SHIELD_SIZE: f32 = 68.0;
const HEALTH_SIZE: egui::Vec2 = egui::vec2(300.0, 30.0);
const HUD_WIDTH: f32 = 500.0;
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
    backpack_open: bool,
}

pub(crate) fn draw_tool_hud(
    mut contexts: EguiContexts,
    mut images: ResMut<Assets<Image>>,
    mut textures: Local<ToolHudTextures>,
    keys: Res<ButtonInput<KeyCode>>,
    menu: Res<MainMenuState>,
    mouse: Res<ButtonInput<MouseButton>>,
    players: Query<(&PlayerLife, Option<&ToolLoadout>), With<LocalPlayer>>,
    mut senders: Query<&mut MessageSender<ToggleToolRequest>, With<Connected>>,
    mut activation: ResMut<crate::client::tool_scripts::PendingToolActivation>,
) {
    activation.0 = None;
    let Some((life, loadout)) = players.iter().next() else {
        return;
    };
    let slots: [Option<i32>; TOOL_HOTBAR_SLOTS] = std::array::from_fn(|slot| {
        loadout.and_then(|loadout| loadout.slots().get(slot).copied().flatten())
    });
    let equipped = loadout.and_then(ToolLoadout::equipped_slot);
    let [shield, backpack] = *textures.icons.get_or_insert_with(|| {
        [SHIELD_PNG, BACKPACK_PNG].map(|bytes| {
            decode_ui_image(bytes)
                .map(|image| contexts.add_image(EguiTextureHandle::Strong(images.add(image))))
        })
    });
    let thumbnails = slots
        .map(|id| id.filter(|&id| id > 0).and_then(|id| textures.thumbnails.texture(id, &mut contexts, &mut images)));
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

    let scale = ui_scale(ctx.content_rect().size());
    let clicked = egui::Area::new(egui::Id::new("client_tool_hud"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -(HUD_INSET * scale).round()))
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
            let bag_response = ui.interact(bag_rect, ui.id().with("backpack"), egui::Sense::click())
                .on_hover_text("Backpack");
            let bag_hover = hover_progress(&bag_response);
            ui.painter().rect_filled(
                bag_rect,
                (CARD_RADIUS * scale).round(),
                SURFACE.lerp_to_gamma(SURFACE_HOVER, bag_hover),
            );
            paint_icon(
                ui.painter(),
                backpack,
                bag_center - egui::vec2(0.0, 0.5) * scale,
                egui::vec2(38.0, 43.0) * scale,
            );

            if bag_response.clicked() && can_toggle {
                textures.backpack_open = !textures.backpack_open;
            }
            let mut clicked = None;
            for (slot, (id, thumbnail)) in slots.into_iter().zip(thumbnails).enumerate() {
                let center = row_center
                    + egui::vec2(
                        (slot as f32 - (TOOL_HOTBAR_SLOTS as f32 - 1.0) / 2.0) * step,
                        0.0,
                    );
                let selected = equipped == Some(slot);
                let slot_id = ui.id().with(slot);
                let hit_side = if selected { SELECTED_SIZE } else { SLOT_SIZE };
                if can_toggle && id.is_some() {
                    let hit_rect = egui::Rect::from_center_size(center, egui::Vec2::splat(hit_side * scale));
                    let response = ui
                        .interact(hit_rect, slot_id, egui::Sense::CLICK)
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if response.clicked_by(egui::PointerButton::Primary) {
                        clicked = Some(slot);
                    }
                }
                let selection = ctx.animate_bool_with_time(slot_id.with("selection"), selected, 0.14);
                let side = egui::lerp(SLOT_SIZE..=SELECTED_SIZE, selection) * scale;
                let rect = egui::Rect::from_center_size(center, egui::Vec2::splat(side));
                paint_slot(ui.painter(), rect, slot, thumbnail, selection, scale);
                if let Some(name) = loadout.and_then(|loadout| loadout.name(slot)) {
                    let label_rect = rect.shrink(5.0 * scale);
                    ui.painter().with_clip_rect(label_rect).text(
                        label_rect.center(), egui::Align2::CENTER_CENTER, name,
                        medium_font(ctx, (12.0 * scale).round()), egui::Color32::WHITE,
                    );
                }
            }
            clicked
        })
        .inner;

    let mut backpack_slot = None;
    if textures.backpack_open && can_toggle {
        egui::Window::new(egui::RichText::new("Backpack").font(medium_font(ctx, 14.0 * scale)))
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -135.0 * scale))
            .collapsible(false)
            .default_width((260.0 * scale).round())
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(SURFACE)
                    .corner_radius((CARD_RADIUS * scale).round())
                    .inner_margin(egui::Margin::same((HUD_INSET * scale).round() as i8))
                    .stroke(egui::Stroke::NONE),
            )
            .open(&mut textures.backpack_open)
            .show(ctx, |ui| {
                style_scrollbar(ui, (2.0 * scale).round().max(1.0), 5.0 * scale, 0.0);
                let style = ui.style_mut();
                style.override_font_id = Some(egui::FontId::proportional(14.0 * scale));
                style.spacing.item_spacing.y = (5.0 * scale).round();
                style.spacing.interact_size = (egui::vec2(40.0, 24.0) * scale).round();
                style.spacing.button_padding = (egui::vec2(8.0, 3.0) * scale).round();
                egui::ScrollArea::vertical().max_height((240.0 * scale).round()).show(ui, |ui| {
                    if let Some(loadout) = loadout.filter(|loadout| loadout.slots().iter().any(Option::is_some)) {
                        for (slot, &id) in loadout.slots().iter().enumerate() {
                            if let Some(id) = id {
                                let name = loadout.name(slot).map(str::to_owned).unwrap_or_else(|| format!("Gear {id}"));
                                if ui.selectable_label(equipped == Some(slot), name).clicked() {
                                    backpack_slot = Some(slot);
                                }
                            }
                        }
                    } else {
                        ui.label("Backpack is empty");
                    }
                });
            });
    }

    if let Some(slot) = clicked.or(backpack_slot).or(shortcut) {
        if let Some(mut toggles) = senders.iter_mut().next() {
            toggles.send::<GameChannel>(ToggleToolRequest { generation: life.generation(), slot: slot as u32 });
        }
    } else if can_toggle && !textures.backpack_open
        && world_pointer_available(ctx)
        && mouse.just_pressed(MouseButton::Left)
        && let Some(tool) = loadout.and_then(ToolLoadout::equipped_id).filter(|id| *id < 0)
    {
        activation.0 = Some(ActivateToolRequest { generation: life.generation(), tool });
    }
}

fn world_pointer_available(ctx: &egui::Context) -> bool {
    !ctx.egui_wants_pointer_input() && !ctx.is_pointer_over_egui()
}

fn paint_slot(
    painter: &egui::Painter,
    rect: egui::Rect,
    slot: usize,
    thumbnail: Option<egui::TextureId>,
    selection: f32,
    scale: f32,
) {
    let radius = (CARD_RADIUS * scale).round();
    painter.rect_filled(rect, radius, SURFACE);
    if let Some(texture) = thumbnail {
        painter.add(
            egui::epaint::RectShape::filled(rect, radius, egui::Color32::WHITE)
                .with_texture(texture, icon_uv()),
        );
    }
    if selection > 0.0 {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(2.0 * scale, SECONDARY_TEXT.gamma_multiply(selection)),
            egui::StrokeKind::Inside,
        );
    }
    let inset = egui::lerp(4.0..=6.0, selection);
    painter.text(
        rect.min + egui::vec2(inset, inset) * scale,
        egui::Align2::LEFT_TOP,
        slot + 1,
        medium_font(painter.ctx(), (14.0 * scale).round()),
        SECONDARY_TEXT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_aim_ignores_pointer_presses_over_ui() {
        let ctx = egui::Context::default();
        for (position, expected) in [(egui::pos2(30.0, 30.0), false), (egui::pos2(280.0, 180.0), true)] {
            let draw = |ui: &mut egui::Ui| {
                egui::Area::new(egui::Id::new("test_hotbar"))
                    .fixed_pos(egui::pos2(20.0, 20.0))
                    .show(ui.ctx(), |ui| {
                        ui.allocate_exact_size(egui::vec2(80.0, 40.0), egui::Sense::click());
                    });
            };
            let _ = ctx.run_ui(egui::RawInput::default(), draw);
            let _ = ctx.run_ui(egui::RawInput {
                events: vec![egui::Event::PointerMoved(position), egui::Event::PointerButton {
                    pos: position, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE,
                }],
                ..default()
            }, |ui| {
                draw(ui);
                assert_eq!(world_pointer_available(ui.ctx()), expected);
            });
            let _ = ctx.run_ui(egui::RawInput {
                events: vec![egui::Event::PointerButton {
                    pos: position, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE,
                }],
                ..default()
            }, draw);
        }
    }
}

fn paint_shield(
    painter: &egui::Painter,
    rect: egui::Rect,
    icon: Option<egui::TextureId>,
    scale: f32,
) {
    painter.rect_filled(rect, (CARD_RADIUS * scale).round(), RAIL);
    let stroke = egui::Stroke::new(3.0 * scale, SURFACE);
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
