use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use bevy::prelude::*;

use super::image::{blend_layers, color_bytes, decode_image};
use crate::client::{PlaytestState, is_playtesting};
use crate::common::core::assets::resolve_asset_path;
use crate::common::net::avatar::{AVATAR_MAX_ASSET_BYTES, AssetKey, ShopItem};

pub(crate) const DEFAULT_FACE_PATH: &str = "content/game/character/def.png";
pub(crate) const MAX_PIXELS: usize = 4096 * 4096;
const URL_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Resource, Default)]
pub struct ClientAvatarStore {
    pub(crate) textures: HashMap<AssetKey, AvatarTexture>,
    pub(crate) meshes: HashMap<AssetKey, Handle<Mesh>>,
    needed: HashSet<AssetKey>,
    transfers: HashMap<AssetKey, AssetTransfer>,
    default_face: OnceLock<Option<Handle<Image>>>,
    skins: HashMap<SkinKey, AssetId<Image>>,
    pub version: u64,
}

pub(crate) struct AvatarTexture {
    pub image: Handle<Image>,
    pub alpha_mode: AlphaMode,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TransferStage {
    AwaitingUrl(Instant),
    Downloading,
    RetryAt(Instant),
    Missing,
}

struct AssetTransfer {
    stage: TransferStage,
    failures: u32,
}

#[derive(PartialEq, Eq, Hash)]
struct SkinKey {
    color: [u8; 3],
    layers: [Option<AssetId<Image>>; 2],
}

impl ClientAvatarStore {
    pub(super) fn set_needed(&mut self, needed: HashSet<AssetKey>) {
        if self.needed == needed {
            return;
        }
        self.meshes.retain(|key, _| needed.contains(key));
        self.textures.retain(|key, _| needed.contains(key));
        self.transfers.retain(|key, transfer| {
            needed.contains(key) || transfer.stage == TransferStage::Downloading
        });
        self.needed = needed;
    }

    pub(super) fn pending_requests(&self, now: Instant, limit: usize) -> Vec<AssetKey> {
        let active = self
            .transfers
            .values()
            .filter(|transfer| {
                matches!(
                    transfer.stage,
                    TransferStage::AwaitingUrl(_) | TransferStage::Downloading
                )
            })
            .count();
        self.needed
            .iter()
            .copied()
            .filter(|key| {
                !self.textures.contains_key(key)
                    && !self.meshes.contains_key(key)
                    && match self.transfer_stage(*key) {
                        None => true,
                        Some(TransferStage::RetryAt(until)) => now >= until,
                        _ => false,
                    }
            })
            .take(limit.saturating_sub(active))
            .collect()
    }

    pub(super) fn transfer_stage(&self, key: AssetKey) -> Option<TransferStage> {
        self.transfers.get(&key).map(|transfer| transfer.stage)
    }

    pub(super) fn set_stage(&mut self, key: AssetKey, stage: TransferStage) {
        self.transfers
            .entry(key)
            .and_modify(|transfer| transfer.stage = stage)
            .or_insert(AssetTransfer { stage, failures: 0 });
    }

    pub(super) fn retry_later(&mut self, key: AssetKey, now: Instant) {
        if let Some(transfer) = self.transfers.get_mut(&key) {
            transfer.failures = transfer.failures.saturating_add(1);
            let delay = Duration::from_secs((1u64 << transfer.failures.min(6)).min(60));
            transfer.stage = TransferStage::RetryAt(now + delay);
        }
    }

    pub(super) fn expire_requests(&mut self, now: Instant) {
        let stalled: Vec<_> = self
            .transfers
            .iter()
            .filter_map(|(&key, transfer)| match transfer.stage {
                TransferStage::AwaitingUrl(since) if now.duration_since(since) >= URL_TIMEOUT => {
                    Some(key)
                }
                _ => None,
            })
            .collect();
        for key in stalled {
            warn!("Avatar asset {key}: timed out waiting for URL");
            self.retry_later(key, now);
        }
    }

    pub(super) fn needs(&self, key: AssetKey) -> bool {
        self.needed.contains(&key)
    }

    pub(super) fn finish(&mut self, key: AssetKey) {
        self.transfers.remove(&key);
    }

    pub(crate) fn texture(&self, item: ShopItem, id: i32) -> Option<&AvatarTexture> {
        self.textures.get(&item.texture(id)?)
    }

    pub(crate) fn accessory(&self, item: ShopItem, id: i32) -> Option<AccessoryAssets> {
        let mesh = self.meshes.get(&item.mesh(id)?)?.clone();
        let texture = self.texture(item, id);
        Some(AccessoryAssets {
            mesh,
            texture: texture.map(|texture| texture.image.clone()),
            alpha_mode: texture.map_or(AlphaMode::Opaque, |texture| texture.alpha_mode),
        })
    }

    pub(super) fn default_face(&self, images: &mut Assets<Image>) -> Option<AssetId<Image>> {
        self.default_face
            .get_or_init(|| {
                let bytes = std::fs::read(resolve_asset_path(DEFAULT_FACE_PATH)).ok()?;
                if bytes.len() > AVATAR_MAX_ASSET_BYTES {
                    return None;
                }
                Some(images.add(decode_image(&bytes)?))
            })
            .as_ref()
            .map(Handle::id)
    }

    pub(super) fn skin(
        &mut self,
        images: &mut Assets<Image>,
        base: Color,
        layers: [Option<AssetId<Image>>; 2],
    ) -> Option<Handle<Image>> {
        let key = SkinKey {
            color: color_bytes(base),
            layers,
        };
        if let Some(handle) = self
            .skins
            .get(&key)
            .and_then(|id| images.get_strong_handle(*id))
        {
            return Some(handle);
        }
        let [first, second] = layers.map(|id| id.and_then(|id| images.get(id)));
        let image = match (first, second) {
            (Some(first), Some(second)) => blend_layers(base, &[first, second]),
            (Some(layer), None) | (None, Some(layer)) => blend_layers(base, &[layer]),
            (None, None) => return None,
        }?;
        let handle = images.add(image);
        self.skins.insert(key, handle.id());
        Some(handle)
    }

    pub(super) fn prune_skins(&mut self, images: &Assets<Image>) {
        self.skins.retain(|_, id| images.contains(*id));
    }
}

#[derive(PartialEq)]
pub(crate) struct AccessoryAssets {
    pub mesh: Handle<Mesh>,
    texture: Option<Handle<Image>>,
    alpha_mode: AlphaMode,
}

impl AccessoryAssets {
    pub(crate) fn material(&self) -> StandardMaterial {
        StandardMaterial {
            base_color_texture: self.texture.clone(),
            perceptual_roughness: 0.7,
            double_sided: true,
            cull_mode: None,
            alpha_mode: self.alpha_mode,
            ..default()
        }
    }

    pub(super) fn components(
        &self,
        materials: &mut Assets<StandardMaterial>,
    ) -> (Mesh3d, MeshMaterial3d<StandardMaterial>) {
        (
            Mesh3d(self.mesh.clone()),
            MeshMaterial3d(materials.add(self.material())),
        )
    }
}

pub fn reset_on_exit(
    mut commands: Commands,
    mut store: ResMut<ClientAvatarStore>,
    playtest: Option<Res<PlaytestState>>,
    dropped_hats: Query<Entity, With<crate::client::hat_drop::DroppedHat>>,
) {
    if is_playtesting(playtest) {
        return;
    }
    store.set_needed(HashSet::new());
    store.skins.clear();
    for hat in &dropped_hats {
        commands.entity(hat).try_despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_lifecycle_limits_in_flight_work_and_backs_off() {
        let mut store = ClientAvatarStore::default();
        let now = Instant::now();
        let first = ShopItem::Hat.mesh(1).unwrap();
        let second = ShopItem::Hat.texture(1).unwrap();
        store.set_needed(HashSet::from([first, second]));
        assert_eq!(store.pending_requests(now, 1).len(), 1);
        store.set_stage(first, TransferStage::AwaitingUrl(now));
        assert!(store.pending_requests(now, 1).is_empty());
        store.expire_requests(now + URL_TIMEOUT);
        assert_eq!(store.pending_requests(now + URL_TIMEOUT, 2), [second]);
        assert_eq!(
            store
                .pending_requests(now + URL_TIMEOUT + Duration::from_secs(2), 2)
                .len(),
            2
        );
    }

    #[test]
    fn reequipping_keeps_a_download_in_flight_and_clears_a_missing_texture() {
        let mut store = ClientAvatarStore::default();
        let mesh = ShopItem::Tool.mesh(1).unwrap();
        let texture = ShopItem::Tool.texture(1).unwrap();
        store.set_needed(HashSet::from([mesh, texture]));
        store.set_stage(mesh, TransferStage::Downloading);
        store.set_stage(texture, TransferStage::Missing);
        assert!(store.pending_requests(Instant::now(), 2).is_empty());
        store.set_needed(HashSet::new());
        assert!(!store.needs(mesh));
        store.set_needed(HashSet::from([mesh, texture]));
        assert_eq!(store.pending_requests(Instant::now(), 2), [texture]);
    }
}
