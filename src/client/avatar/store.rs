use super::image::blend_stack;
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};

use crate::client::{PlaytestState, is_playtesting};
use crate::common::core::assets::resolve_asset_path;
use crate::common::net::avatar::{AVATAR_MAX_ASSET_BYTES, AvatarAppearance};

pub(crate) const DEFAULT_FACE_PATH: &str = "content/game/character/def.png";

pub(crate) const DEFAULT_FACE_KEY: &str = "local:faces:def";

pub(crate) const STALL_SECS: u64 = 30;

pub(crate) const MAX_PIXELS: usize = 4096 * 4096;

#[derive(Resource, Default)]
pub struct ClientAvatarStore {
    pub textures: HashMap<String, Handle<Image>>,
    pub(crate) alpha_modes: HashMap<String, AlphaMode>,
    pub meshes: HashMap<String, Handle<Mesh>>,
    pub requested: HashSet<String>,
    pub(crate) progress_at: HashMap<String, std::time::Instant>,
    pub(crate) downloading: HashSet<String>,
    pub(crate) retries: HashMap<String, (u32, std::time::Instant)>,
    pub(crate) raw_png: HashMap<String, Vec<u8>>,
    pub version: u64,
}

impl ClientAvatarStore {
    pub(crate) fn retry_later(&mut self, key: &str) {
        let attempts = self
            .retries
            .get(key)
            .map_or(1, |(n, _)| n.saturating_add(1));
        let delay = std::time::Duration::from_secs((1u64 << attempts.min(6)).min(60));
        self.retries.insert(
            key.to_string(),
            (attempts, std::time::Instant::now() + delay),
        );
    }

    pub(crate) fn can_request(&self, key: &str, now: std::time::Instant) -> bool {
        !self.requested.contains(key)
            && !self.downloading.contains(key)
            && self.retries.get(key).is_none_or(|(_, until)| *until <= now)
    }

    pub(crate) fn texture_alpha_mode(&self, key: &str) -> AlphaMode {
        self.alpha_modes
            .get(key)
            .copied()
            .unwrap_or(AlphaMode::Opaque)
    }
}

#[derive(Component, Default)]
pub struct AvatarVisualState {
    pub applied: Option<AvatarAppearance>,
    pub hats: Vec<Entity>,
    pub tool: Option<Entity>,
    pub version_seen: u64,
}

pub(crate) fn face_bytes(store: &mut ClientAvatarStore) -> Option<Vec<u8>> {
    if let Some(bytes) = store.raw_png.get(DEFAULT_FACE_KEY) {
        return Some(bytes.clone());
    }
    let path = resolve_asset_path(DEFAULT_FACE_PATH);
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() || bytes.len() > AVATAR_MAX_ASSET_BYTES {
        return None;
    }
    store
        .raw_png
        .insert(DEFAULT_FACE_KEY.to_string(), bytes.clone());
    Some(bytes)
}

pub(crate) fn color_hex(color: Color) -> String {
    let c = color.to_srgba();
    format!(
        "#{:02x}{:02x}{:02x}",
        (c.red * 255.0) as u8,
        (c.green * 255.0) as u8,
        (c.blue * 255.0) as u8
    )
}

pub(crate) fn cached_img(
    store: &mut ClientAvatarStore,
    images: &mut Assets<Image>,
    key: String,
    base: Color,
    layers: &[Vec<u8>],
) -> Option<Handle<Image>> {
    if layers.is_empty() {
        return None;
    }
    if let Some(found) = store.textures.get(&key) {
        return Some(found.clone());
    }
    let refs: Vec<&[u8]> = layers.iter().map(|b| b.as_slice()).collect();
    let img = blend_stack(base, &refs)?;
    let handle = images.add(img);
    store.textures.insert(key, handle.clone());
    Some(handle)
}

pub(crate) fn layer_data(store: &ClientAvatarStore, key: Option<&str>) -> Option<Vec<u8>> {
    store.raw_png.get(key?).cloned()
}

pub(crate) fn drop_stalled(store: &mut ClientAvatarStore) {
    let now = std::time::Instant::now();
    let stalled: Vec<String> = store
        .progress_at
        .keys()
        .filter(|key| {
            store
                .progress_at
                .get(*key)
                .is_none_or(|at| now.duration_since(*at).as_secs() >= STALL_SECS)
        })
        .cloned()
        .collect();
    for key in stalled {
        warn!("Avatar asset {key}: stalled, re-requesting");
        store.requested.remove(&key);
        store.progress_at.remove(&key);
        store.retry_later(&key);
    }
}

pub fn reset_on_exit(mut store: ResMut<ClientAvatarStore>, playtest: Option<Res<PlaytestState>>) {
    if is_playtesting(playtest) {
        return;
    }
    if !store.requested.is_empty() || !store.progress_at.is_empty() {
        store.requested.clear();
        store.progress_at.clear();
    }
    store.retries.clear();
}

#[cfg(test)]
mod request_tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn request_lifecycle_avoids_duplicates_and_backs_off() {
        let mut store = ClientAvatarStore::default();
        let key = "mesh:hat:1";
        assert!(store.can_request(key, Instant::now()));
        store.requested.insert(key.to_string());
        assert!(!store.can_request(key, Instant::now()));
        store.requested.remove(key);
        store.downloading.insert(key.to_string());
        assert!(!store.can_request(key, Instant::now()));
        store.downloading.remove(key);
        store.retry_later(key);
        assert!(!store.can_request(key, Instant::now()));
        assert!(store.can_request(key, Instant::now() + std::time::Duration::from_secs(3)));
        store.retry_later(key);
        assert!(!store.can_request(key, Instant::now() + std::time::Duration::from_secs(3)));
    }
}
