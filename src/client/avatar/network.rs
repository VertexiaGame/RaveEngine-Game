use std::io::Read;
use std::time::{Duration, Instant};

use bevy::prelude::*;
use crossbeam_channel::{Receiver, Sender, bounded};
use lightyear::prelude::*;

use super::image::{decode_image, image_alpha_mode, load_accessory_mesh};
use super::store::{AvatarTexture, ClientAvatarStore, TransferStage};
use crate::common::net::avatar::{
    AVATAR_MAX_ASSET_BYTES, AssetKey, AssetKind, AvatarAppearance, ShopItem, parse_key,
};
use crate::common::net::messages::{AvatarAssetRequest, AvatarAssetUrl, GameChannel};
use crate::common::net::tool_loadout::ToolLoadout;

const DOWNLOAD_WORKERS: usize = 4;
const MAX_ACTIVE_TRANSFERS: usize = 16;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15);

pub fn request_missing(
    people: Query<&AvatarAppearance>,
    loadouts: Query<&ToolLoadout>,
    mut store: ResMut<ClientAvatarStore>,
    mut senders: Query<&mut MessageSender<AvatarAssetRequest>, With<Connected>>,
) {
    store.set_needed(
        people
            .iter()
            .flat_map(AvatarAppearance::needed_assets)
            // Stowed tools keep their assets ready for the next equip.
            .chain(loadouts.iter().flat_map(|loadout| {
                loadout.slots().iter().flatten().flat_map(|&id| {
                    [ShopItem::Tool.mesh(id), ShopItem::Tool.texture(id)]
                        .into_iter()
                        .flatten()
                })
            }))
            .collect(),
    );
    let now = Instant::now();
    store.expire_requests(now);
    let Some(mut sender) = senders.iter_mut().next() else {
        return;
    };
    for key in store.pending_requests(now, MAX_ACTIVE_TRANSFERS) {
        sender.send::<GameChannel>(AvatarAssetRequest {
            key: key.to_string(),
        });
        store.set_stage(key, TransferStage::AwaitingUrl(now));
    }
}

pub fn handle_urls(
    mut inboxes: Query<&mut MessageReceiver<AvatarAssetUrl>, With<Connected>>,
    mut store: ResMut<ClientAvatarStore>,
    mut pool: ResMut<AvatarDownloadPool>,
) {
    for mut inbox in &mut inboxes {
        for msg in inbox.receive() {
            let Some(key) = parse_key(&msg.key) else {
                continue;
            };
            if !matches!(
                store.transfer_stage(key),
                Some(TransferStage::AwaitingUrl(_))
            ) {
                continue;
            }
            let url = key.url();
            if key.to_string() != msg.key || url != msg.url {
                warn!("Avatar asset {key}: server returned an unexpected key or URL");
            } else if pool.submit(key, url) {
                store.set_stage(key, TransferStage::Downloading);
                continue;
            }
            store.retry_later(key, Instant::now());
        }
    }
}

pub fn poll_downloads(
    pool: Res<AvatarDownloadPool>,
    mut store: ResMut<ClientAvatarStore>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(pool) = &pool.0 else {
        return;
    };
    for (key, result) in pool.results.try_iter().take(DOWNLOAD_WORKERS) {
        if !store.needs(key) {
            store.finish(key);
            continue;
        }
        match result {
            Ok(Some(asset)) => {
                asset.insert(&mut store, &mut images, &mut meshes, key);
                store.finish(key);
            }
            Ok(None) => store.set_stage(key, TransferStage::Missing),
            Err(error) => {
                warn!("Avatar asset {key}: {error}");
                store.retry_later(key, Instant::now());
            }
        }
    }
}

enum DecodedAvatarAsset {
    Texture(Box<Image>, AlphaMode),
    Mesh(Box<Mesh>),
}

impl DecodedAvatarAsset {
    fn load(key: AssetKey, bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() || bytes.len() > AVATAR_MAX_ASSET_BYTES {
            return Err(format!("invalid asset size ({} bytes)", bytes.len()));
        }
        match key.kind() {
            AssetKind::Texture => {
                let image = decode_image(bytes).ok_or("texture decode failed")?;
                let alpha_mode = image_alpha_mode(&image);
                Ok(Self::Texture(Box::new(image), alpha_mode))
            }
            AssetKind::Mesh => load_accessory_mesh(bytes)
                .map(|mesh| Self::Mesh(Box::new(mesh)))
                .ok_or_else(|| "mesh decode failed".into()),
        }
    }

    fn insert(
        self,
        store: &mut ClientAvatarStore,
        images: &mut Assets<Image>,
        meshes: &mut Assets<Mesh>,
        key: AssetKey,
    ) {
        match self {
            Self::Texture(image, alpha_mode) => {
                store.textures.insert(
                    key,
                    AvatarTexture {
                        image: images.add(*image),
                        alpha_mode,
                    },
                );
            }
            Self::Mesh(mesh) => {
                store.meshes.insert(key, meshes.add(*mesh));
            }
        }
        store.version += 1;
    }
}

#[cfg(test)]
pub(crate) fn ingest_bytes(
    store: &mut ClientAvatarStore,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    key: &str,
    bytes: &[u8],
) -> bool {
    let Some(key) = parse_key(key) else {
        return false;
    };
    let Ok(asset) = DecodedAvatarAsset::load(key, bytes) else {
        return false;
    };
    asset.insert(store, images, meshes, key);
    true
}

type DownloadResult = (AssetKey, Result<Option<DecodedAvatarAsset>, String>);

struct AvatarDownloadWorkers {
    jobs: Sender<(AssetKey, String)>,
    results: Receiver<DownloadResult>,
}

impl AvatarDownloadWorkers {
    fn start() -> Self {
        let (job_tx, job_rx) = bounded::<(AssetKey, String)>(MAX_ACTIVE_TRANSFERS);
        let (result_tx, result_rx) = bounded(MAX_ACTIVE_TRANSFERS);
        for _ in 0..DOWNLOAD_WORKERS {
            let jobs = job_rx.clone();
            let results = result_tx.clone();
            std::thread::spawn(move || {
                let client = crate::common::net::api::blocking_client(DOWNLOAD_TIMEOUT);
                while let Ok((key, url)) = jobs.recv() {
                    let result = match &client {
                        Ok(client) => fetch_download(client, key, &url),
                        Err(error) => Err(error.clone()),
                    };
                    if results.send((key, result)).is_err() {
                        break;
                    }
                }
            });
        }
        Self {
            jobs: job_tx,
            results: result_rx,
        }
    }
}

fn fetch_download(
    client: &reqwest::blocking::Client,
    key: AssetKey,
    url: &str,
) -> Result<Option<DecodedAvatarAsset>, String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("download failed: {e}"))?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND && key.is_optional_texture() {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(format!("download returned {status}"));
    }
    if resp
        .content_length()
        .is_some_and(|len| len > AVATAR_MAX_ASSET_BYTES as u64)
    {
        return Err("asset too large".to_string());
    }
    let bytes = read_limited(resp)?;
    DecodedAvatarAsset::load(key, &bytes).map(Some)
}

fn read_limited(reader: impl Read) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(AVATAR_MAX_ASSET_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("failed to read download: {e}"))?;
    if bytes.len() > AVATAR_MAX_ASSET_BYTES {
        return Err("asset too large".to_string());
    }
    Ok(bytes)
}

#[derive(Resource, Default)]
pub struct AvatarDownloadPool(Option<AvatarDownloadWorkers>);

impl AvatarDownloadPool {
    fn submit(&mut self, key: AssetKey, url: String) -> bool {
        self.0
            .get_or_insert_with(AvatarDownloadWorkers::start)
            .jobs
            .try_send((key, url))
            .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::net::avatar::ShopItem;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    #[test]
    fn download_allows_a_missing_hat_texture_and_retries_a_missing_mesh() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/asset", listener.local_addr().unwrap());
        let server =
            std::thread::spawn(move || {
                for mut stream in listener.incoming().take(2).map(Result::unwrap) {
                    stream
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .unwrap();
                    for line in BufReader::new(&stream).lines() {
                        if line.unwrap().is_empty() {
                            break;
                        }
                    }
                    stream.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                ).unwrap();
                }
            });
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let texture = ShopItem::Hat.texture(1).unwrap();
        let mesh = ShopItem::Hat.mesh(1).unwrap();
        assert!(matches!(fetch_download(&client, texture, &url), Ok(None)));
        assert!(matches!(fetch_download(&client, mesh, &url), Err(error) if error.contains("404")));
        server.join().unwrap();
    }

    #[test]
    fn response_size_is_limited_during_read() {
        let valid = vec![42; AVATAR_MAX_ASSET_BYTES];
        assert_eq!(read_limited(valid.as_slice()).unwrap().len(), valid.len());
        let oversized = std::io::repeat(1).take(AVATAR_MAX_ASSET_BYTES as u64 + 100);
        assert!(read_limited(oversized).is_err());
    }

    #[test]
    fn invalid_download_is_not_cached() {
        let mut store = ClientAvatarStore::default();
        let mut images = Assets::<Image>::default();
        let mut meshes = Assets::<Mesh>::default();
        assert!(!ingest_bytes(
            &mut store,
            &mut images,
            &mut meshes,
            "texture:hat:1",
            b"invalid"
        ));
        assert!(store.textures.is_empty());
        assert_eq!(store.version, 0);
    }
}
