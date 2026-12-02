use super::image::{decode_image, image_alpha_mode, load_hat};
use super::store::{ClientAvatarStore, drop_stalled};
use bevy::prelude::*;
use lightyear::prelude::*;
use std::collections::HashSet;
use std::io::Read;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::common::net::avatar::{AVATAR_MAX_ASSET_BYTES, AvatarAppearance, asset_url, parse_key};

const DOWNLOAD_WORKERS: usize = 4;
const DOWNLOAD_QUEUE_CAP: usize = 64;
const DOWNLOAD_SECS: u64 = 15;

pub fn request_missing(
    people: Query<&AvatarAppearance>,
    mut store: ResMut<ClientAvatarStore>,
    mut senders: Query<&mut MessageSender<crate::common::net::messages::AvatarAssetRequest>>,
) {
    let Some(mut sender) = senders.iter_mut().next() else {
        return;
    };
    let mut needed: HashSet<String> = HashSet::new();
    for person in &people {
        for key in person.needed_keys() {
            if store.textures.contains_key(&key) || store.meshes.contains_key(&key) {
                continue;
            }
            if !store.can_request(&key, Instant::now()) {
                continue;
            }
            needed.insert(key);
        }
    }
    for key in needed {
        let _ = sender.send::<crate::common::net::messages::GameChannel>(
            crate::common::net::messages::AvatarAssetRequest { key: key.clone() },
        );
        store.requested.insert(key.clone());
        store.progress_at.insert(key, Instant::now());
    }
}

pub fn handle_urls(
    mut inboxes: Query<&mut MessageReceiver<crate::common::net::messages::AvatarAssetUrl>>,
    mut store: ResMut<ClientAvatarStore>,
    mut pool: ResMut<AvatarDownloadPool>,
) {
    pool.ensure_started();
    for mut inbox in &mut inboxes {
        for msg in inbox.receive() {
            let key = msg.key.trim();
            if !store.requested.contains(key) {
                continue;
            }
            let Some(resolved) = asset_url(key) else {
                continue;
            };
            if resolved.key != key || resolved.url != msg.url {
                warn!(
                    "Avatar asset {key}: unexpected url {}, re-requesting",
                    msg.url
                );
                store.requested.remove(key);
                store.progress_at.remove(key);
                store.retry_later(key);
                continue;
            }
            store.requested.remove(key);
            store.progress_at.remove(key);
            if pool.submit(resolved.key, resolved.url) {
                store.downloading.insert(key.to_string());
            } else {
                store.retry_later(key);
            }
        }
    }
}

pub fn poll_downloads(
    pool: Res<AvatarDownloadPool>,
    mut store: ResMut<ClientAvatarStore>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (key, result) in pool.drain_results() {
        store.downloading.remove(&key);
        let loaded = match result {
            Ok(bytes) if !bytes.is_empty() && bytes.len() <= AVATAR_MAX_ASSET_BYTES => {
                store.textures.contains_key(&key)
                    || store.meshes.contains_key(&key)
                    || ingest_bytes(&mut store, &mut images, &mut meshes, &key, &bytes)
            }
            Ok(bytes) => {
                warn!("Avatar asset {key}: rejected {} bytes", bytes.len());
                false
            }
            Err(e) => {
                warn!("Avatar asset {key}: download failed: {e}");
                false
            }
        };
        if loaded {
            store.retries.remove(&key);
            store.requested.remove(&key);
            store.progress_at.remove(&key);
        } else {
            store.retry_later(&key);
        }
    }
    drop_stalled(&mut store);
}

pub(crate) fn ingest_bytes(
    store: &mut ClientAvatarStore,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    key: &str,
    bytes: &[u8],
) -> bool {
    match parse_key(key) {
        Some(p) if p.kind == "texture" => match decode_image(bytes) {
            Some(img) => {
                let alpha_mode = image_alpha_mode(&img);
                let handle = images.add(img);
                store.textures.insert(key.to_string(), handle);
                store.alpha_modes.insert(key.to_string(), alpha_mode);
                store.raw_png.insert(key.to_string(), bytes.to_vec());
                store.version += 1;
                true
            }
            None => {
                warn!("Avatar asset {key}: texture decode failed");
                false
            }
        },
        Some(p) if p.kind == "mesh" => match load_hat(bytes) {
            Some(mesh) => {
                let handle = meshes.add(mesh);
                store.meshes.insert(key.to_string(), handle);
                store.version += 1;
                true
            }
            None => {
                warn!("Avatar asset {key}: mesh decode failed");
                false
            }
        },
        _ => {
            warn!("Avatar asset {key}: unknown asset kind");
            false
        }
    }
}

struct AvatarDownloadWorkers {
    jobs: crossbeam_channel::Sender<(String, String)>,
    results: Mutex<crossbeam_channel::Receiver<(String, Result<Vec<u8>, String>)>>,
}

impl AvatarDownloadWorkers {
    fn start() -> Self {
        let (job_tx, job_rx) = crossbeam_channel::bounded::<(String, String)>(DOWNLOAD_QUEUE_CAP);
        let (res_tx, res_rx) =
            crossbeam_channel::bounded::<(String, Result<Vec<u8>, String>)>(DOWNLOAD_QUEUE_CAP);
        for _ in 0..DOWNLOAD_WORKERS {
            let jobs = job_rx.clone();
            let results = res_tx.clone();
            std::thread::spawn(move || {
                let client =
                    crate::common::net::api::blocking_client(Duration::from_secs(DOWNLOAD_SECS));
                while let Ok((key, url)) = jobs.recv() {
                    let result = match &client {
                        Ok(client) => fetch_download(client, &url),
                        Err(error) => Err(error.clone()),
                    };
                    let _ = results.send((key, result));
                }
            });
        }
        Self {
            jobs: job_tx,
            results: Mutex::new(res_rx),
        }
    }
}

fn fetch_download(client: &reqwest::blocking::Client, url: &str) -> Result<Vec<u8>, String> {
    let resp = client
        .get(url)
        .send()
        .map_err(|e| format!("avatar asset download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "avatar asset download returned error: {}",
            resp.status()
        ));
    }
    if resp
        .content_length()
        .is_some_and(|len| len > AVATAR_MAX_ASSET_BYTES as u64)
    {
        return Err("avatar asset too large".to_string());
    }
    read_limited(resp)
}

fn read_limited(reader: impl Read) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    reader
        .take(AVATAR_MAX_ASSET_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("failed to read avatar asset download: {e}"))?;
    if bytes.len() > AVATAR_MAX_ASSET_BYTES {
        return Err("avatar asset too large".to_string());
    }
    Ok(bytes)
}

#[derive(Resource, Default)]
pub struct AvatarDownloadPool(Option<Arc<AvatarDownloadWorkers>>);

impl AvatarDownloadPool {
    fn ensure_started(&mut self) {
        if self.0.is_none() {
            self.0 = Some(Arc::new(AvatarDownloadWorkers::start()));
        }
    }

    fn submit(&self, key: String, url: String) -> bool {
        match &self.0 {
            Some(workers) => workers.jobs.try_send((key, url)).is_ok(),
            None => false,
        }
    }

    fn drain_results(&self) -> Vec<(String, Result<Vec<u8>, String>)> {
        match &self.0 {
            Some(workers) => match workers.results.lock() {
                Ok(rx) => rx.try_iter().collect(),
                Err(_) => Vec::new(),
            },
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod download_tests {
    use super::*;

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
        assert!(!store.textures.contains_key("texture:hat:1"));
        assert_eq!(store.version, 0);
    }
}
