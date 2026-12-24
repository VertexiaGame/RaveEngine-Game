use bevy::prelude::*;
use bevy::window::{CursorIcon, CustomCursor, CustomCursorImage};
use crate::common::game::assets::{
    caches::{ImageAssetCache, PendingImageFetches, current_user_ukey},
    fetch::AssetFetchPool,
    images::request_image,
};

pub const CLIENT_CURSOR_ASSET_PATH: &str = "content/game/ui/cursor.png";

pub fn apply_client_cursor(
    asset_server: Res<AssetServer>,
    mut commands: Commands,
    windows: Query<(Entity, Option<&CursorIcon>), With<Window>>,
    mut cached: Local<Option<Handle<Image>>>,
    mut egui_global: Option<ResMut<bevy_egui::EguiGlobalSettings>>,
    mut egui_contexts: Query<&mut bevy_egui::EguiContextSettings>,
    playtest: Option<Res<super::PlaytestState>>,
    detector: Res<super::detectors::DetectorCursor>,
    images: Res<ImageAssetCache>,
    mut pending: ResMut<PendingImageFetches>,
    mut fetches: ResMut<AssetFetchPool>,
    client_ukey: Option<Res<super::ClientUkey>>,
    auth: Option<Res<crate::studio::auth::StudioAuthStore>>,
) {
    if !super::is_playtesting(playtest) {
        return;
    }
    if let Some(global) = egui_global.as_mut() {
        if global.enable_cursor_icon_updates {
            global.enable_cursor_icon_updates = false;
        }
    }
    for mut settings in &mut egui_contexts {
        if settings.enable_cursor_icon_updates {
            settings.enable_cursor_icon_updates = false;
        }
    }
    let asset = detector.asset.and_then(|id| {
        request_image(id, &images, &mut pending, &mut fetches, current_user_ukey(auth, client_ukey));
        images.images.get(&id).cloned()
    });
    let custom = |handle| CursorIcon::Custom(CustomCursor::Image(CustomCursorImage {
        handle,
        hotspot: (0, 0),
        ..default()
    }));
    let cursor = asset.map(custom)
        .or_else(|| detector.icon.map(CursorIcon::from))
        .unwrap_or_else(|| custom(cached.get_or_insert_with(|| asset_server.load(CLIENT_CURSOR_ASSET_PATH)).clone()));
    for (entity, current) in &windows {
        if current != Some(&cursor) {
            commands.entity(entity).insert(cursor.clone());
        }
    }
}
