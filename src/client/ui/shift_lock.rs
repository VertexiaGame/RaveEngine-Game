use bevy::prelude::*;
use bevy_egui::EguiContexts;
use bevy_egui::egui;

pub const SHIFT_LOCK_CURSOR_ASSET_PATH: &str = "content/game/ui/cursorlocked.png";
pub const SHIFT_LOCK_CURSOR_RADIUS: f32 = 10.0;
pub const SHIFT_LOCK_CURSOR_OUTLINE_PX: f32 = 3.0;
pub const SHIFT_LOCK_CURSOR_STROKE_PX: f32 = 1.75;
pub const SHIFT_LOCK_CURSOR_DOT_PX: f32 = 2.25;
pub const SHIFT_LOCK_CURSOR_SIZE_PX: f32 = 32.0;
pub const SHIFT_LOCK_ANIMATION_TIME: f32 = 0.12;
pub const SHIFT_LOCK_REFERENCE_WIDTH: f32 = 1280.0;

#[derive(Default)]
pub struct ShiftLockCursorTexture {
    handle: Option<Handle<Image>>,
    id: Option<egui::TextureId>,
}

pub fn shift_lock_cursor_visible(shift_lock: bool, in_first_person: bool, menu_open: bool) -> bool {
    shift_lock && !in_first_person && !menu_open
}

pub fn shift_lock_cursor_grow(anim: f32) -> f32 {
    0.5 + 0.5 * anim
}

pub fn shift_lock_cursor_extents(extent: f32, width: f32, height: f32) -> (f32, f32) {
    let fit = extent / width.max(height).max(1.0);
    (width * fit, height * fit)
}

pub fn draw_shift_lock_cursor(
    mut contexts: EguiContexts,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    camera_query: Query<
        &crate::client::player::CameraSettings,
        With<crate::client::player::PlayerCamera>,
    >,
    menu: Option<Res<crate::client::ui::MainMenuState>>,
    detector: Option<Res<crate::client::detectors::DetectorCursor>>,
    mut texture: Local<ShiftLockCursorTexture>,
) {
    let Some(settings) = camera_query.iter().next() else {
        return;
    };
    let menu_open = menu.is_some_and(|menu| menu.visible);
    let visible = shift_lock_cursor_visible(
        settings.shift_lock || detector.is_some_and(|cursor| cursor.gamepad),
        settings.current_distance <= 0.6,
        menu_open,
    );

    let handle = texture
        .handle
        .get_or_insert_with(|| asset_server.load(SHIFT_LOCK_CURSOR_ASSET_PATH))
        .clone();
    let loaded = images.get(&handle).is_some();
    crate::client::ui::main_menu::prepare_icon(&handle, &mut images);
    let id = *texture.id.get_or_insert_with(|| {
        contexts.add_image(bevy_egui::EguiTextureHandle::Strong(handle.clone()))
    });

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let anim = ctx.animate_bool_with_time(
        egui::Id::new("client_shift_lock_cursor_visible"),
        visible,
        SHIFT_LOCK_ANIMATION_TIME,
    );
    if anim <= 0.01 {
        return;
    }

    let scale = (ctx.content_rect().width() / SHIFT_LOCK_REFERENCE_WIDTH).clamp(0.7, 1.2);
    let center = ctx.content_rect().center();
    let mut painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("client_shift_lock_cursor"),
    ));
    painter.multiply_opacity(anim);
    let grow = shift_lock_cursor_grow(anim);
    let extent = SHIFT_LOCK_CURSOR_SIZE_PX * scale * grow;
    if loaded {
        let (width, height) = images.get(&handle).map_or((1.0, 1.0), |image| {
            let size = image.texture_descriptor.size;
            (size.width.max(1) as f32, size.height.max(1) as f32)
        });
        let (draw_width, draw_height) = shift_lock_cursor_extents(extent, width, height);
        painter.image(
            id,
            egui::Rect::from_center_size(center, egui::vec2(draw_width, draw_height)),
            crate::client::ui::main_menu::icon_uv(),
            egui::Color32::WHITE,
        );
    } else {
        let radius = SHIFT_LOCK_CURSOR_RADIUS * scale * grow;
        painter.circle_stroke(
            center,
            radius,
            egui::Stroke::new(
                SHIFT_LOCK_CURSOR_OUTLINE_PX * scale,
                egui::Color32::from_rgb(10, 10, 10),
            ),
        );
        painter.circle_stroke(
            center,
            radius,
            egui::Stroke::new(SHIFT_LOCK_CURSOR_STROKE_PX * scale, egui::Color32::WHITE),
        );
        painter.circle_filled(
            center,
            (SHIFT_LOCK_CURSOR_DOT_PX + 1.0) * scale,
            egui::Color32::from_rgb(10, 10, 10),
        );
        painter.circle_filled(
            center,
            SHIFT_LOCK_CURSOR_DOT_PX * scale,
            egui::Color32::WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_is_visible_only_while_locked_in_third_person_without_menu() {
        assert!(shift_lock_cursor_visible(true, false, false));
        assert!(!shift_lock_cursor_visible(false, false, false));
        assert!(!shift_lock_cursor_visible(true, true, false));
        assert!(!shift_lock_cursor_visible(true, false, true));
    }

    #[test]
    fn cursor_pops_in_with_the_animation() {
        let grown = shift_lock_cursor_grow(1.0);
        let starting = shift_lock_cursor_grow(0.0);
        let halfway = shift_lock_cursor_grow(0.5);
        assert_eq!(grown, 1.0);
        assert_eq!(starting, 0.5);
        assert!(starting < halfway && halfway < grown);
    }

    #[test]
    fn cursor_extents_preserve_aspect_ratio() {
        let (w, h) = shift_lock_cursor_extents(32.0, 28.0, 28.0);
        assert_eq!((w, h), (32.0, 32.0));
        let (w, h) = shift_lock_cursor_extents(32.0, 64.0, 32.0);
        assert_eq!((w, h), (32.0, 16.0));
        let (w, h) = shift_lock_cursor_extents(32.0, 32.0, 64.0);
        assert_eq!((w, h), (16.0, 32.0));
        let (w, h) = shift_lock_cursor_extents(32.0, 0.0, 0.0);
        assert_eq!((w, h), (0.0, 0.0));
    }
}
